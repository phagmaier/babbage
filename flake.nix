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
      ];
      prepareGame = ''
        cargo build --locked -p babbage-bridge
        mkdir -p game/.godot
        echo 'res://babbage.gdextension' > game/.godot/extension_list.cfg
        godot4 --headless --path game --import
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
          timeout 60 godot4 --headless --path game --script res://checks/check.gd
        '';
      };

      devShells.${system}.default = pkgs.mkShell { packages = tools; };
    };
}
