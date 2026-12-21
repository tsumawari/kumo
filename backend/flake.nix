{
  description = "Kumo backend (Go) development environment";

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
          go_1_26
          gopls      # Go language server for your IDE
          gotools    # goimports, etc.
        ];

        shellHook = ''
          export GOBIN="$PWD/bin"
          export PATH="$GOBIN:$PATH"
          export GOPATH="$PWD/.go"
          export GOMODCACHE="$PWD/.go/cache"
          if [ -f "go.mod" ]; then
            go mod download
          fi
          go version
          [ -x ./dev.sh ] && ./dev.sh start   # launch the server in the background
        '';
      };
    };
}
