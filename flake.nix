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
          pkgs = nixpkgs.legacyPackages.${system};
          rustBin = rust-overlay.lib.mkRustBin { } pkgs;

          # The stable Rust that rust-toolchain.toml names, so that rustup and
          # this shell build with the same compiler. rust-overlay carries the
          # hash of every release, so none is needed here.
          rustToolchain = rustBin.fromRustupToolchainFile ./rust-toolchain.toml;

          # The nightly rustfmt that the options in rustfmt.toml need.
          # Formatting is the only nightly tool.
          rustfmtNightly = rustBin.nightly."2026-12-21".rustfmt;
        in
        {
          default = pkgs.mkShell {
            packages = [
              # Before the toolchain, so that `cargo fmt` finds this rustfmt.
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
