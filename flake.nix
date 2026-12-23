{
  description = "Development environment for the CoinGecko supply API";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      nixpkgs,
      rust-overlay,
      ...
    }:

    let
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];

      forAllSystems = nixpkgs.lib.genAttrs systems;

    in
    {
      devShells = forAllSystems (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
          };

          rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          rustfmtNightly = pkgs.rust-bin.nightly."2026-12-21".rustfmt;
        in
        {
          default = pkgs.mkShell {
            packages = [
              # Prefer nightly rustfmt over the stable toolchain's rustfmt.
              rustfmtNightly
              rustToolchain

              pkgs.cargo-deny
              pkgs.cargo-llvm-cov
              pkgs.foundry
              pkgs.jq
              pkgs.just
              pkgs.rumdl
              pkgs.taplo
            ];

            hardeningDisable = [ "fortify" ];

            RUST_SRC_PATH = "${rustToolchain}/lib/rustlib/src/rust/library";
          };
        }
      );
    };
}
