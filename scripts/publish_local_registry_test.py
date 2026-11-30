import importlib.util
import pathlib
import unittest


class PublishLocalRegistryTest(unittest.TestCase):
    SCRIPT: pathlib.Path = pathlib.Path(__file__).resolve().parent / "publish-local-registry.py"
    VERSION: str = "0.1.0-wip.abc1234"

    @classmethod
    def publisher(cls) -> object:
        spec = importlib.util.spec_from_file_location("publish_local_registry", cls.SCRIPT)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        publisher_class = module.LocalRegistryPublisher
        return publisher_class.__new__(publisher_class)

    def test_a_path_dependency_without_a_version_gets_the_pinned_version_and_registry(self) -> None:
        line = 'dyckr = { path = "../dyckr" }\n'
        rewritten = self.publisher().rewritten_manifest(line, self.VERSION)
        self.assertEqual(rewritten, 'dyckr = { path = "../dyckr", version = "=0.1.0-wip.abc1234", registry = "dyckr" }\n')

    def test_a_path_dependency_with_a_version_gets_its_version_replaced(self) -> None:
        line = 'dyckr = { path = "../dyckr", version = "=0.0.0-phase4" }\n'
        rewritten = self.publisher().rewritten_manifest(line, self.VERSION)
        self.assertEqual(rewritten, 'dyckr = { path = "../dyckr", version = "=0.1.0-wip.abc1234", registry = "dyckr" }\n')

    def test_other_keys_after_the_version_are_kept(self) -> None:
        line = 'dyckr-source = { path = "../dyckr-source", version = "=0.0.0-phase4", features = ["test-support"] }\n'
        rewritten = self.publisher().rewritten_manifest(line, self.VERSION)
        expected = 'dyckr-source = { path = "../dyckr-source", version = "=0.1.0-wip.abc1234", registry = "dyckr", features = ["test-support"] }\n'
        self.assertEqual(rewritten, expected)

    def test_the_package_version_and_publish_lines_are_rewritten(self) -> None:
        manifest = '[package]\nname = "dyckr"\nversion = "0.0.0-phase4"\npublish = false\n'
        rewritten = self.publisher().rewritten_manifest(manifest, self.VERSION)
        self.assertEqual(rewritten, '[package]\nname = "dyckr"\nversion = "0.1.0-wip.abc1234"\npublish = ["dyckr"]\n')

    def test_the_check_accepts_a_rewritten_manifest(self) -> None:
        publisher = self.publisher()
        line = 'dyckr = { path = "../dyckr", version = "=0.0.0-phase4" }\n'
        rewritten = publisher.rewritten_manifest(line, self.VERSION)
        self.assertIsNone(publisher.check_path_dependencies("dyckr-source", rewritten, self.VERSION))

    def test_the_check_refuses_a_path_dependency_it_could_not_pin(self) -> None:
        line = 'dyckr = { version = "1", path = "../dyckr" }\n'
        with self.assertRaises(SystemExit) as refused:
            self.publisher().check_path_dependencies("dyckr-source", line, self.VERSION)
        self.assertEqual(refused.exception.code, 2)

    def test_the_check_refuses_a_path_dependency_with_two_versions(self) -> None:
        line = 'dyckr = { path = "../dyckr", version = "=0.1.0-wip.abc1234", registry = "dyckr", version = "=0.0.0-phase4" }\n'
        with self.assertRaises(SystemExit) as refused:
            self.publisher().check_path_dependencies("dyckr-source", line, self.VERSION)
        self.assertEqual(refused.exception.code, 2)


if __name__ == "__main__":
    unittest.main()
