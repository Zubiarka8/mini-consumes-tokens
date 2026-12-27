import unittest
from interface.counter import Counter

class CounterTests(unittest.TestCase):
    def test_increment_and_reset(self):
        counter = Counter()
        self.assertEqual(counter.increment(), 1)
        self.assertEqual(counter.increment(), 2)
        counter.reset()
        self.assertEqual(counter.value, 0)
