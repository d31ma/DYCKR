#!/usr/bin/env python3
import argparse
import hashlib
import io
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib


class LocalRegistryPublisher:
    DISK_ROOT: str = "/Volumes/DYCKR-PKG"
    REGISTRY: str = "/Volumes/DYCKR-PKG/registry"
    INDEX_URL: str = "file:///Volumes/DYCKR-PKG/index"
    CRATES_IO_INDEX: str = "https://github.com/rust-lang/crates.io-index"
    REGISTRY_NAME: str = "dyckr"
    VERSION_PREFIX: str = "0.1.0-wip."
    SHORT_SHA_LENGTH: int = 7
    CRATES: tuple[str, ...] = (
        "tachyon-diagnostics",
        "tachyon-contracts",
        "tachyon-duplication",
        "dyckr",
        "dyckr-source",
    )
    OUTSIDE_FILES_CRATE: str = "tachyon-contracts"
    VERSION_FILE_OLD: str = 'Path::new("../../VERSION")'
    VERSION_FILE_NEW: str = 'Path::new("VERSION")'
    API_FOLDER_OLD: str = '"../../../api/"'
    API_FOLDER_NEW: str = '"../api/"'
    API_FOLDER_USES: int = 3
    EXIT_REFUSED: int = 3

    def __init__(self, repository: pathlib.Path, revision: str, registry: pathlib.Path, test_registry: bool) -> None:
        self.repository: pathlib.Path = repository
        self.revision: str = revision
        self.registry: pathlib.Path = registry
        self.test_registry: bool = test_registry

    @staticmethod
    def main() -> int:
        options = LocalRegistryPublisher.parse_options()
        repository = pathlib.Path(__file__).resolve().parent.parent
        registry = pathlib.Path(options.test_registry or LocalRegistryPublisher.REGISTRY)
        publisher = LocalRegistryPublisher(repository, options.rev, registry, options.test_registry is not None)
        return publisher.run()

    @staticmethod
    def parse_options() -> argparse.Namespace:
        parser = argparse.ArgumentParser(
            description="Publish DYCKR's library crates at one commit into the local Cargo registry on the DYCKR-PKG disk."
        )
        parser.add_argument("--rev", default="HEAD", help="the commit to publish (default: HEAD)")
        parser.add_argument(
            "--test-registry",
            default=None,
            help="write to this folder instead of the disk (tests only; no mount check)",
        )
        return parser.parse_args()

    def run(self) -> int:
        self.check_registry()
        sha = self.git_output(["rev-parse", "--verify", f"{self.revision}^{{commit}}"])
        version = self.VERSION_PREFIX + sha[: self.SHORT_SHA_LENGTH]
        self.say(f"commit {sha}, version {version}, registry {self.registry}")
        self.refuse_existing(version)
        with tempfile.TemporaryDirectory(prefix="dyckr-publish-") as work:
            work_folder = pathlib.Path(work)
            export = self.export_commit(sha, work_folder)
            staging = self.prepare_staging(work_folder)
            self.rewrite_manifests(export, version)
            self.copy_outside_files(export)
            self.write_cargo_config(export, staging)
            order = self.dependency_order(export)
            packages = self.package_all(export, work_folder, staging, version, order)
            self.install(packages, version)
        self.say(f"published {version}: {', '.join(order)}")
        return 0

    def check_registry(self) -> None:
        if self.test_registry:
            self.say(f"TEST registry {self.registry} (not the DYCKR-PKG disk)")
            return
        if not os.path.ismount(self.DISK_ROOT):
            self.fail(f"the DYCKR disk is not mounted: {self.DISK_ROOT} is not a mount point. Attach DYCKR-PKG and run again.")
        if not self.registry.is_dir():
            self.fail(f"the registry folder {self.registry} does not exist on the DYCKR disk.")

    def refuse_existing(self, version: str) -> None:
        states = {name: self.published_state(name, version) for name in self.CRATES}
        half = [name for name, state in states.items() if state == "half"]
        if half:
            self.fail(self.half_install_message(half, version), self.EXIT_REFUSED)
        found = [name for name, state in states.items() if state == "full"]
        if found:
            self.fail(
                f"version {version} is already in {self.registry} for: {', '.join(found)}. "
                "A published version is never rewritten; nothing was written.",
                self.EXIT_REFUSED,
            )

    def published_state(self, name: str, version: str) -> str:
        has_crate = (self.registry / f"{name}-{version}.crate").exists()
        has_line = self.is_listed(name, version)
        if has_crate and has_line:
            return "full"
        if has_crate or has_line:
            return "half"
        return "none"

    def is_listed(self, name: str, version: str) -> bool:
        index_file = self.registry / "index" / self.index_path(name)
        if not index_file.is_file():
            return False
        lines = [line for line in index_file.read_text().splitlines() if line.strip()]
        return any(json.loads(line).get("vers") == version for line in lines)

    def half_install_message(self, names: list[str], version: str) -> str:
        files = [str(self.registry / f"{name}-{version}.crate") for name in names]
        indexes = [str(self.registry / "index" / self.index_path(name)) for name in names]
        return (
            f"version {version} is only partly installed in {self.registry} for: {', '.join(names)} "
            "(a .crate file without its index line, or an index line without its .crate file). "
            f"Nothing was written. To retry, remove these .crate files if they exist: {', '.join(files)}; "
            f"and remove the {version} line, if present, from: {', '.join(indexes)}."
        )

    def export_commit(self, sha: str, work_folder: pathlib.Path) -> pathlib.Path:
        export = work_folder / "export"
        archive = subprocess.run(
            ["git", "-C", str(self.repository), "archive", "--format=tar", sha],
            check=True,
            capture_output=True,
        ).stdout
        with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
            tar.extractall(export, filter="data")
        return export

    def prepare_staging(self, work_folder: pathlib.Path) -> pathlib.Path:
        staging = work_folder / "staging"
        (staging / "index").mkdir(parents=True)
        return staging

    def rewrite_manifests(self, export: pathlib.Path, version: str) -> None:
        for name in self.CRATES:
            manifest = export / "crates" / name / "Cargo.toml"
            rewritten = self.rewritten_manifest(manifest.read_text(), version)
            self.check_path_dependencies(name, rewritten, version)
            manifest.write_text(rewritten)

    def check_path_dependencies(self, name: str, text: str, version: str) -> None:
        pinned = f'version = "={version}", registry = "{self.REGISTRY_NAME}"'
        unpinned = [line for line in text.splitlines() if "path =" in line and pinned not in line]
        if unpinned:
            self.fail(f"{name}/Cargo.toml has a path dependency this script cannot rewrite: {unpinned[0].strip()}")

    def rewritten_manifest(self, text: str, version: str) -> str:
        with_version = re.sub(r'(?m)^version = "[^"]+"', f'version = "{version}"', text, count=1)
        with_publish = re.sub(r"(?m)^publish = false$", f'publish = ["{self.REGISTRY_NAME}"]', with_version)
        return re.sub(
            r'\{ path = "\.\./([a-z0-9-]+)"',
            lambda match: f'{{ path = "../{match.group(1)}", version = "={version}", registry = "{self.REGISTRY_NAME}"',
            with_publish,
        )

    def copy_outside_files(self, export: pathlib.Path) -> None:
        crate = export / "crates" / self.OUTSIDE_FILES_CRATE
        self.replace_exactly(crate / "build.rs", self.VERSION_FILE_OLD, self.VERSION_FILE_NEW, 1)
        shutil.copyfile(export / "VERSION", crate / "VERSION")
        self.replace_exactly(crate / "src" / "lib.rs", self.API_FOLDER_OLD, self.API_FOLDER_NEW, self.API_FOLDER_USES)
        shutil.copytree(export / "api", crate / "api")

    def replace_exactly(self, path: pathlib.Path, old: str, new: str, count: int) -> None:
        text = path.read_text()
        if text.count(old) != count:
            self.fail(f"{path.name} of {self.OUTSIDE_FILES_CRATE} no longer has {old} {count} times; update this script.")
        path.write_text(text.replace(old, new))

    def write_cargo_config(self, export: pathlib.Path, staging: pathlib.Path) -> None:
        config = export / ".cargo" / "config.toml"
        config.parent.mkdir(exist_ok=True)
        config.write_text(
            f'[registries.{self.REGISTRY_NAME}]\nindex = "{self.INDEX_URL}"\n\n'
            f'[source.{self.REGISTRY_NAME}]\nregistry = "{self.INDEX_URL}"\nreplace-with = "dyckr-staging"\n\n'
            f'[source.dyckr-staging]\nlocal-registry = "{staging}"\n'
        )

    def dependency_order(self, export: pathlib.Path) -> list[str]:
        packages = self.metadata(export)
        internal = {name: self.internal_dependencies(packages[name]) for name in self.CRATES}
        order: list[str] = []
        while len(order) < len(self.CRATES):
            ready = [name for name in self.CRATES if name not in order and internal[name] <= set(order)]
            if not ready:
                self.fail(f"the DYCKR crates depend on each other in a cycle: {internal}")
            order.append(ready[0])
        return order

    def internal_dependencies(self, package: dict) -> set[str]:
        return {dependency["name"] for dependency in package["dependencies"] if dependency["name"] in self.CRATES}

    def metadata(self, export: pathlib.Path) -> dict[str, dict]:
        output = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--no-deps", "--offline"],
            cwd=export,
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        return {package["name"]: package for package in json.loads(output)["packages"]}

    def package_all(
        self, export: pathlib.Path, work_folder: pathlib.Path, staging: pathlib.Path, version: str, order: list[str]
    ) -> list[tuple[str, pathlib.Path, str]]:
        built: list[tuple[str, pathlib.Path, str]] = []
        for name in order:
            crate_file = self.package_one(export, work_folder, name, version)
            manifest = self.unpack(crate_file, work_folder / "unpacked") / "Cargo.toml"
            line = self.index_line(self.packaged_metadata(export, manifest), self.packaged_features(manifest), crate_file)
            self.add_to_registry(staging, name, crate_file, line)
            built.append((name, crate_file, line))
        return built

    def package_one(self, export: pathlib.Path, work_folder: pathlib.Path, name: str, version: str) -> pathlib.Path:
        target = work_folder / "target"
        self.say(f"cargo package -p {name}")
        subprocess.run(
            ["cargo", "package", "-p", name, "--no-verify", "--allow-dirty", "--registry", self.REGISTRY_NAME],
            cwd=export,
            check=True,
            env={**os.environ, "CARGO_TARGET_DIR": str(target)},
        )
        return target / "package" / f"{name}-{version}.crate"

    @staticmethod
    def unpack(crate_file: pathlib.Path, folder: pathlib.Path) -> pathlib.Path:
        with tarfile.open(crate_file, "r:gz") as tar:
            tar.extractall(folder, filter="data")
        return folder / crate_file.name.removesuffix(".crate")

    @staticmethod
    def packaged_metadata(export: pathlib.Path, manifest: pathlib.Path) -> dict:
        output = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--no-deps", "--offline", "--manifest-path", str(manifest)],
            cwd=export,
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        return json.loads(output)["packages"][0]

    @staticmethod
    def packaged_features(manifest: pathlib.Path) -> dict[str, list[str]]:
        with manifest.open("rb") as file:
            return tomllib.load(file).get("features", {})

    def index_line(self, package: dict, declared_features: dict[str, list[str]], crate_file: pathlib.Path) -> str:
        features, features2 = self.split_features(declared_features)
        entry: dict = {
            "name": package["name"],
            "vers": package["version"],
            "deps": [self.index_dependency(dependency) for dependency in package["dependencies"]],
            "cksum": hashlib.sha256(crate_file.read_bytes()).hexdigest(),
            "features": features,
            "yanked": False,
            "links": package.get("links"),
            "rust_version": package.get("rust_version"),
        }
        if features2:
            entry["features2"] = features2
            entry["v"] = 2
        return json.dumps(entry, separators=(",", ":"))

    def split_features(self, features: dict[str, list[str]]) -> tuple[dict, dict]:
        plain = {name: values for name, values in features.items() if not self.uses_new_syntax(values)}
        new_syntax = {name: values for name, values in features.items() if self.uses_new_syntax(values)}
        return plain, new_syntax

    @staticmethod
    def uses_new_syntax(values: list[str]) -> bool:
        return any(value.startswith("dep:") or "?/" in value for value in values)

    def index_dependency(self, dependency: dict) -> dict:
        entry: dict = {
            "name": dependency["rename"] or dependency["name"],
            "req": dependency["req"],
            "features": dependency["features"],
            "optional": dependency["optional"],
            "default_features": dependency["uses_default_features"],
            "target": dependency["target"],
            "kind": dependency["kind"] or "normal",
        }
        if dependency["rename"]:
            entry["package"] = dependency["name"]
        registry = self.dependency_registry(dependency)
        if registry:
            entry["registry"] = registry
        return entry

    def dependency_registry(self, dependency: dict) -> str | None:
        if dependency["name"] in self.CRATES:
            return None
        return dependency["registry"] or self.CRATES_IO_INDEX

    def add_to_registry(self, registry: pathlib.Path, name: str, crate_file: pathlib.Path, line: str) -> None:
        index_file = registry / "index" / self.index_path(name)
        index_file.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(crate_file, registry / crate_file.name)
        with index_file.open("a") as index:
            index.write(line + "\n")

    def install(self, packages: list[tuple[str, pathlib.Path, str]], version: str) -> None:
        self.refuse_existing(version)
        for name, crate_file, line in packages:
            temporary = self.registry / f".{crate_file.name}.partial"
            shutil.copyfile(crate_file, temporary)
            os.replace(temporary, self.registry / crate_file.name)
            index_file = self.registry / "index" / self.index_path(name)
            index_file.parent.mkdir(parents=True, exist_ok=True)
            with index_file.open("a") as index:
                index.write(line + "\n")
                index.flush()
                os.fsync(index.fileno())
            self.say(f"installed {crate_file.name} and index/{self.index_path(name)}")

    @staticmethod
    def index_path(name: str) -> str:
        lower = name.lower()
        if len(lower) <= 2:
            return f"{len(lower)}/{lower}"
        if len(lower) == 3:
            return f"3/{lower[0]}/{lower}"
        return f"{lower[0:2]}/{lower[2:4]}/{lower}"

    def git_output(self, arguments: list[str]) -> str:
        return subprocess.run(
            ["git", "-C", str(self.repository), *arguments], check=True, capture_output=True, text=True
        ).stdout.strip()

    @staticmethod
    def say(message: str) -> None:
        print(f"=== publish-local-registry: {message}", flush=True)

    @staticmethod
    def fail(message: str, code: int = 2) -> None:
        print(f"publish-local-registry: error: {message}", file=sys.stderr, flush=True)
        raise SystemExit(code)


if __name__ == "__main__":
    sys.exit(LocalRegistryPublisher.main())
