{
  description = "Babbage, a puzzle game about building a language model";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

  outputs =
    { nixpkgs, ... }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      tools = with pkgs; [
        cargo
        clippy
        godot_4_7
        rustc
        rustfmt
        stdenv.cc
        xvfb-run
      ];
      prepareGame = ''
        cargo build --locked -p babbage-bridge
        mkdir -p game/.godot
        echo 'res://babbage.gdextension' > game/.godot/extension_list.cfg
        godot4 --headless --path game --import
      '';
      windowsPkgs = pkgs.pkgsCross.mingw-msvcrt-x86_64;
      rustSource = pkgs.lib.fileset.unions [
        ./Cargo.toml
        ./Cargo.lock
        ./crates
        ./data/names/names.txt
      ];
      libraryFor =
        platform: options:
        platform.rustPlatform.buildRustPackage (
          {
            name = "babbage-bridge";
            src = pkgs.lib.fileset.toSource {
              root = ./.;
              fileset = rustSource;
            };
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [
              "-p"
              "babbage-bridge"
            ];
            doCheck = false;
          }
          // options
        );
      linuxLibrary = libraryFor pkgs {
        postFixup = "patchelf --remove-rpath $out/lib/libbabbage_bridge.so";
      };
      windowsLibrary = libraryFor windowsPkgs { stripAllList = [ "bin" ]; };
      noticesFor =
        rustTarget: options:
        pkgs.stdenvNoCC.mkDerivation (
          {
            name = "babbage-notices";
            src = pkgs.lib.fileset.toSource {
              root = ./.;
              fileset = pkgs.lib.fileset.union rustSource ./licences;
            };
            inherit rustTarget;
            cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./Cargo.lock; };
            nativeBuildInputs = [
              pkgs.cargo
              pkgs.rustc
              pkgs.rustPlatform.cargoSetupHook
            ];
            godotSource = pkgs.godot_4_7.src;
            godotVersion = pkgs.godot_4_7.version;
            rustLibrarySource = pkgs.rustPlatform.rustLibSrc;
            licenceTexts = "${pkgs.spdx-license-list-data.text}/text";
            buildPhase = ''crateSources="$cargoDeps" bash licences/collect.sh "$out"'';
            dontInstall = true;
            dontFixup = true;
          }
          // options
        );
      downloadFor =
        {
          preset,
          program,
          library,
          notices,
          archive,
          pack,
          packTools ? [ ],
        }:
        pkgs.stdenvNoCC.mkDerivation {
          name = archive;
          src = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.difference ./game (
              pkgs.lib.fileset.unions [
                ./game/checks
                (pkgs.lib.fileset.maybeMissing ./game/.godot)
              ]
            );
          };
          nativeBuildInputs = [ pkgs.godot_4_7 ] ++ packTools;
          buildPhase = ''
            export HOME="$TMPDIR"
            mkdir -p "$HOME/.local/share/godot" target/debug game/bin game/.godot Babbage
            ln -s ${pkgs.godot_4_7-export-templates-bin}/share/godot/export_templates "$HOME/.local/share/godot/"
            ln -s ${linuxLibrary}/lib/libbabbage_bridge.so target/debug/
            cp ${library} game/bin/
            echo 'res://babbage.gdextension' > game/.godot/extension_list.cfg
            godot4 --headless --path game --import
            godot4 --headless --path game --export-release ${preset} "$PWD/Babbage/${program}"
            test -f Babbage/${baseNameOf library}
            install -m 644 ${./LICENSE} Babbage/LICENSE.txt
            install -m 644 -D -t Babbage/licences ${notices}/*
          '';
          installPhase = ''
            mkdir "$out"
            ${pack}
          '';
          dontFixup = true;
        };
      linuxArchive = "babbage-linux-x86_64.tar.gz";
      linuxDownload = downloadFor {
        preset = "Linux";
        program = "Babbage.x86_64";
        library = "${linuxLibrary}/lib/libbabbage_bridge.so";
        notices = noticesFor "x86_64-unknown-linux-gnu" { };
        archive = linuxArchive;
        pack = ''
          tar --sort=name --mtime=@1 --owner=0 --group=0 --numeric-owner --mode=u+w -c Babbage \
            | gzip -9n > "$out/$name"
        '';
      };
      librariesInWindows = pkgs.writeText "libraries-in-windows" ''
        api-ms-win-core-synch-l1-2-0.dll
        bcryptprimitives.dll
        kernel32.dll
        msvcrt.dll
        ntdll.dll
        userenv.dll
        ws2_32.dll
      '';
      windowsDownload = downloadFor {
        preset = "Windows";
        program = "Babbage.exe";
        library = "${windowsLibrary}/bin/babbage_bridge.dll";
        notices = noticesFor "x86_64-pc-windows-gnu" {
          mingwSource = windowsPkgs.windows.mingw_w64.src;
        };
        archive = "babbage-windows-x86_64.zip";
        packTools = [
          pkgs.zip
          windowsPkgs.buildPackages.binutils-unwrapped
        ];
        pack = ''
          x86_64-w64-mingw32-objdump -p Babbage/babbage_bridge.dll | sed -n 's/.*DLL Name: //p' > needed
          test -s needed
          if grep -vixF -f ${librariesInWindows} needed; then
            echo "The library needs the files above, which may be missing from a player's computer."
            exit 1
          fi
          find Babbage -exec touch --date=1980-01-01T00:00Z {} +
          find Babbage -type f | sort | TZ=UTC zip -9 -X -@ "$out/$name"
        '';
      };
      checkGroups = builtins.attrNames (builtins.fromJSON (builtins.readFile ./game/checks/groups.json));
      playGroups = options: ''
        failed=0
        players=()
        for group in "''${groups[@]}"; do
          timeout 60 godot4 ${options} --path game --script res://checks/check.gd -- "$group" &
          players+=("$!")
        done
        for running in "''${players[@]}"; do
          wait "$running" || failed=1
        done
        exit "$failed"
      '';
      projectCommand =
        name: description: text:
        let
          command = pkgs.writeShellApplication {
            inherit name text;
            runtimeInputs = tools;
          };
        in
        {
          type = "app";
          program = "${command}/bin/${name}";
          meta = { inherit description; };
        };
      downloadCommand =
        name: description: download:
        projectCommand name description ''
          mkdir -p target/downloads
          install -m 644 ${download}/${download.name} target/downloads/
          sha256sum target/downloads/${download.name}
        '';
    in
    {
      apps.${system} = {
        play = projectCommand "babbage-play" "Build and open the game" ''
          ${prepareGame}
          exec godot4 --path game "$@"
        '';
        check = projectCommand "babbage-check" "Check the Rust code and the game without a window" ''
          cargo fmt --all --check
          cargo clippy --locked --workspace --all-targets -- -D warnings
          cargo test --locked --workspace
          ${prepareGame}
          groups=(${toString checkGroups})
          ${playGroups "--headless"}
        '';
        shots = projectCommand "babbage-shots" "Play the game check and save pictures of it" ''
          if [[ -z "''${BABBAGE_PICTURES:-}" ]]; then
            BABBAGE_PICTURES="$PWD/target/shots"
            export BABBAGE_PICTURES
            rm -rf "$BABBAGE_PICTURES"
            mkdir -p "$BABBAGE_PICTURES"
            ${prepareGame}
            env -u WAYLAND_DISPLAY LP_NUM_THREADS=1 xvfb-run -a -s "-screen 0 1280x720x24" "$0" "$@"
            find "$BABBAGE_PICTURES" -name '*.png' | sort
            exit
          fi
          groups=("$@")
          if [[ "$#" == 0 ]]; then
            groups=(${toString checkGroups})
          fi
          ${playGroups "--display-driver x11 --rendering-driver opengl3 --audio-driver Dummy"}
        '';
        tour =
          projectCommand "babbage-tour" "Save pictures of every screen and find text that doesn't fit"
            ''
              if [[ -z "''${BABBAGE_PICTURES:-}" ]]; then
                BABBAGE_PICTURES="$PWD/target/tour"
                export BABBAGE_PICTURES
                rm -rf "$BABBAGE_PICTURES"
                mkdir -p "$BABBAGE_PICTURES"
                cargo run --release --locked -p babbage-core --bin finish_game -- "$BABBAGE_PICTURES/finished" &
                finishing="$!"
                ${prepareGame}
                wait "$finishing"
                exec env -u WAYLAND_DISPLAY LP_NUM_THREADS=1 xvfb-run -a -s "-screen 0 1920x1080x24" "$0"
              fi
              failed=0
              visitors=()
              for window in 1040x600 1280x720 1920x1080; do
                for half in 0 1; do
                  save="$BABBAGE_PICTURES/save-$window-$half"
                  cp -r "$BABBAGE_PICTURES/finished/Babbage" "$save"
                  BABBAGE_SAVE="$save/progress.toml" timeout 120 godot4 --display-driver x11 \
                    --rendering-driver opengl3 --audio-driver Dummy --path game \
                    --script res://checks/tour.gd -- "$window" "$half" &
                  visitors+=("$!")
                done
              done
              for running in "''${visitors[@]}"; do
                wait "$running" || failed=1
              done
              rm -r "$BABBAGE_PICTURES"/save-*
              exit "$failed"
            '';
        download = downloadCommand "babbage-download" "Make the Linux download" linuxDownload;
        download-windows =
          downloadCommand "babbage-download-windows" "Make the Windows download"
            windowsDownload;
        check-download =
          projectCommand "babbage-check-download" "Play the Linux download in Ubuntu 22.04"
            ''
              archive=$(realpath "''${1:-target/downloads/${linuxArchive}}")
              image=$(docker build -q game/checks/download)
              docker run --rm --network none \
                -v "$archive:/download.tar.gz:ro" \
                -v "$PWD/game:/game:ro" \
                "$image" /game/checks/download/play_download.sh /download.tar.gz
            '';
      };

      devShells.${system}.default = pkgs.mkShell { packages = tools; };
    };
}
