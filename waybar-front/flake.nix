{
  description = "Kumo Waybar frontend (Rust + GTK4) development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
  };

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        buildInputs = with pkgs; [
          cargo
          rustc
          rust-analyzer   # Rust language server for your IDE
          clippy
          rustfmt
          pkg-config      # lets the gtk crates find the C libraries below
          gtk4
          gtk4-layer-shell
        ];

        # lets rust-analyzer jump into the standard library
        RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";

        shellHook = ''
          cargo --version
          [ -x ./dev.sh ] && ./dev.sh start   # launch the frontend in the background
        '';
      };
    };
}
