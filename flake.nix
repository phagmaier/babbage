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
      library = pkgs.rustPlatform.buildRustPackage {
        name = "babbage-bridge";
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [
            ./Cargo.toml
            ./Cargo.lock
            ./crates
            ./data/names/names.txt
          ];
        };
        cargoLock.lockFile = ./Cargo.lock;
        cargoBuildFlags = [
          "-p"
          "babbage-bridge"
        ];
        doCheck = false;
        postFixup = "patchelf --remove-rpath $out/lib/libbabbage_bridge.so";
      };
      linuxDownload = pkgs.stdenvNoCC.mkDerivation {
        name = "babbage-linux-download";
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.difference ./game (
            pkgs.lib.fileset.unions [
              ./game/checks
              (pkgs.lib.fileset.maybeMissing ./game/.godot)
            ]
          );
        };
        nativeBuildInputs = [ pkgs.godot_4_7 ];
        buildPhase = ''
          export HOME="$TMPDIR"
          mkdir -p "$HOME/.local/share/godot" target/debug game/bin game/.godot Babbage
          ln -s ${pkgs.godot_4_7-export-templates-bin}/share/godot/export_templates "$HOME/.local/share/godot/"
          ln -s ${library}/lib/libbabbage_bridge.so target/debug/
          cp ${library}/lib/libbabbage_bridge.so game/bin/
          echo 'res://babbage.gdextension' > game/.godot/extension_list.cfg
          godot4 --headless --path game --import
          godot4 --headless --path game --export-release Linux "$PWD/Babbage/Babbage.x86_64"
          test -f Babbage/libbabbage_bridge.so
        '';
        installPhase = ''
          mkdir "$out"
          tar --sort=name --mtime=@1 --owner=0 --group=0 --numeric-owner --mode=u+w -c Babbage \
            | gzip -9n > "$out/${linuxArchive}"
        '';
        dontFixup = true;
      };
      linuxArchive = "babbage-linux-x86_64.tar.gz";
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
        download = projectCommand "babbage-download" "Make the Linux download" ''
          mkdir -p target/downloads
          install -m 644 ${linuxDownload}/${linuxArchive} target/downloads/
          sha256sum target/downloads/${linuxArchive}
        '';
        check-download =
          projectCommand "babbage-check-download" "Play the Linux download in Ubuntu 22.04"
            ''
              archive=$(realpath "''${1:-target/downloads/${linuxArchive}}")
              image=$(docker build -q game/checks/download)
              docker run --rm --network none \
                -v "$archive:/download.tar.gz:ro" \
                -v "$PWD/game/checks:/checks:ro" \
                -v "$PWD/game/levels:/levels:ro" \
                "$image" /checks/download/play_download.sh
            '';
      };

      devShells.${system}.default = pkgs.mkShell { packages = tools; };
    };
}
