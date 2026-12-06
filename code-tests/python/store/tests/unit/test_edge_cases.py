"""The deliberate edge-case modules behave as documented."""

import asyncio
import unittest

from store.edge_cases import constructs, duplicates, shadowing, signatures


class SignatureTests(unittest.TestCase):
    def test_positional_only(self) -> None:
        self.assertEqual(signatures.positional_only(1), 3)
        with self.assertRaises(TypeError):
            signatures.positional_only(first=1)  # type: ignore[call-arg]

    def test_keyword_only(self) -> None:
        self.assertEqual(signatures.keyword_only("a", upper=True, suffix="!"), "A!")
        with self.assertRaises(TypeError):
            signatures.keyword_only("a", True)  # type: ignore[misc]

    def test_mixed_kinds(self) -> None:
        result = signatures.mixed_kinds(1, 2, 3, 4, 5, d=6, z=7)
        self.assertEqual(result["extra"], 10)
        self.assertEqual(result["d"], 6)

    def test_optional_values(self) -> None:
        self.assertEqual(signatures.optional_values(3), 3)
        self.assertEqual(signatures.optional_values(None, "x"), "x")
        self.assertIsNone(signatures.optional_values())

    def test_unannotated(self) -> None:
        self.assertIsNone(signatures.no_annotations(1, flag=True))
        self.assertEqual(signatures.no_annotations(1, 2, 3, extra=1), 5)

    def test_return_paths(self) -> None:
        self.assertEqual([signatures.multiple_return_paths(v) for v in (-1, 0, 1)], [None, "zero", "positive"])

    def test_literal_and_callable(self) -> None:
        self.assertEqual(signatures.literal_return("b"), 2)
        self.assertEqual(signatures.callable_parameter(lambda x: x + 1, [1, 2]), [2, 3])

    def test_default_expression(self) -> None:
        self.assertEqual(signatures.default_expression(), 9)

    def test_forward_reference(self) -> None:
        parent = signatures.TreeNode("root")
        child = signatures.TreeNode("leaf", parent)
        self.assertIs(signatures.forward_reference(child), parent)
        self.assertEqual(child.depth(), 1)


class ShadowingTests(unittest.TestCase):
    def test_local_total_does_not_replace_function(self) -> None:
        self.assertEqual(shadowing.total([1, 2, 3]), 6)
        self.assertTrue(callable(shadowing.total))

    def test_closures(self) -> None:
        self.assertEqual(shadowing.outer(3)(1), 6)
        counter = shadowing.counter_factory()
        self.assertEqual((counter(), counter()), (1, 2))

    def test_global_counter(self) -> None:
        before = shadowing.counter
        self.assertEqual(shadowing.bump_global(), before + 1)
        self.assertEqual(shadowing.parameter_shadows_global(4), 8)

    def test_deep_nesting(self) -> None:
        self.assertEqual(shadowing.deeply_nested(1), 1 + 1 + 1 + 1)

    def test_comprehension_variable_does_not_leak(self) -> None:
        self.assertEqual(shadowing.comprehension_scopes([[1], [2]]), [1, 2, -1])

    def test_same_name_in_two_classes(self) -> None:
        self.assertEqual(shadowing.Alpha().describe(), "ALPHA")
        self.assertEqual(shadowing.Beta().describe(), "beta")
        self.assertEqual(shadowing.Beta().format_amount(5), "5 EUR")

    def test_loop_variables(self) -> None:
        self.assertEqual(shadowing.loop_variables([" a "]), ["a", shadowing.DEFAULT_LABEL])

    def test_lambda_defaults(self) -> None:
        self.assertEqual([f() for f in shadowing.lambda_default_capture()], [0, 1, 2])


class ConstructTests(unittest.TestCase):
    def test_decorator_with_arguments(self) -> None:
        self.assertEqual(constructs.decorated_function(2), 4)
        self.assertEqual(constructs.decorated_function.tags, ("alpha", "beta"))  # type: ignore[attr-defined]
        self.assertEqual(constructs.decorated_function.__name__, "decorated_function")

    def test_property_and_setter(self) -> None:
        temperature = constructs.Temperature(100)
        self.assertEqual(temperature.fahrenheit, 212)
        temperature.celsius = 0
        self.assertEqual(temperature.fahrenheit, 32)
        self.assertTrue(constructs.Temperature.is_valid(0))
        self.assertAlmostEqual(constructs.Temperature.from_fahrenheit(32).celsius, 0)

    def test_context_managers(self) -> None:
        with constructs.managed("db") as resource:
            self.assertTrue(resource.active)
        self.assertFalse(resource.active)

    def test_generators(self) -> None:
        self.assertEqual(list(constructs.countdown(3)), [3, 2, 1])
        self.assertEqual(list(constructs.delegating()), [3, 2, 1, 10, 20])

    def test_async_functions(self) -> None:
        self.assertEqual(asyncio.run(constructs.gather_values()), [1, 2])

        async def collect() -> list[int]:
            return [value async for value in constructs.async_numbers(3)]

        self.assertEqual(asyncio.run(collect()), [0, 1, 2])

    def test_multiple_inheritance_order(self) -> None:
        self.assertEqual(constructs.Combined().serialize(), "{}loggable")
        self.assertEqual([c.__name__ for c in constructs.Combined.__mro__][:3],
                         ["Combined", "Loggable", "Serializable"])

    def test_protocol_and_enums(self) -> None:
        class File:
            def close(self) -> None:
                pass

        self.assertIsInstance(File(), constructs.Closeable)
        self.assertTrue(constructs.Priority.HIGH.is_urgent())
        self.assertIs(constructs.Direction.NORTH.opposite(), constructs.Direction.SOUTH)

    def test_exception_chaining(self) -> None:
        with self.assertRaises(constructs.HighLevelError) as caught:
            constructs.chained_errors(0)
        self.assertIsInstance(caught.exception.__cause__, ZeroDivisionError)
        self.assertEqual(constructs.chained_errors(5), 2)


class DuplicateTests(unittest.TestCase):
    def test_duplicates_behave_identically(self) -> None:
        self.assertEqual(duplicates.normalize_name_a("  ada   lovelace "),
                         duplicates.normalize_name_b("  ada   lovelace "))
        for keeper in (duplicates.ScoreKeeperA(), duplicates.ScoreKeeperB()):
            keeper.add(2)
            keeper.add(4)
            self.assertEqual(keeper.average(), 3)
            with self.assertRaises(ValueError):
                keeper.add(-1)


if __name__ == "__main__":
    unittest.main()
