import unittest

import spreat


class SpreatTests(unittest.TestCase):
    def test_geometry_and_cells(self):
        pos = spreat.Position(1, 2)
        board = pos.board
        self.assertEqual(len(board), 7)
        self.assertEqual(board.radius, 1)
        self.assertEqual(board.coordinates(0), (0, 1))
        self.assertEqual(board.degree(0), len(board.neighbors(0)))
        self.assertTrue(all(0 in board.neighbors(i) for i in board.neighbors(0)))
        self.assertEqual(pos.cells, [(0, None)] * 7)
        self.assertEqual(pos.legal_moves(), list(range(7)))
        self.assertEqual(pos.current_player, 0)
        self.assertEqual(pos.move_count, 0)

    def test_move_trace_and_persistence(self):
        pos = spreat.Position(1, 2)
        trace = pos.play_with_trace(0)
        self.assertEqual(trace.target, 0)
        self.assertEqual(trace.explosions, [])
        self.assertEqual(trace.position.cells[0], (1, 0))
        self.assertEqual(trace.position.atom_total(0), 1)
        self.assertEqual(trace.position.current_player, 1)
        self.assertFalse(trace.position.can_play(0))
        self.assertEqual(pos.cells[0], (0, None))
        self.assertEqual(trace.position.cells, pos.play(0).cells)

    def test_fifo_explosion_and_win(self):
        board = spreat.Board(1)
        cells = [(0, None)] * len(board)
        cells[0] = (board.degree(0) - 1, 0)
        cells[board.neighbors(0)[0]] = (1, 1)
        pos = spreat.Position.from_stable_cells(1, 2, 0, cells)
        trace = pos.play_with_trace(0)
        self.assertEqual(trace.explosions[0], 0)
        self.assertEqual(trace.position.winner, 0)
        self.assertIsNone(trace.position.choose_move("weak"))
        self.assertEqual(trace.position.legal_moves(), [])
        self.assertEqual(trace.position.cells, pos.play(0).cells)
        self.assertEqual(pos.cells, cells)

    def test_computer_choice(self):
        pos = spreat.Position(1, 2).play(0)
        first = pos.choose_move("medium", max_depth=3, node_budget=50)
        second = pos.choose_move("medium", max_depth=3, node_budget=50)
        self.assertIn(first.field, pos.legal_moves())
        self.assertEqual(first.field, second.field)
        self.assertEqual(first.score, second.score)
        self.assertEqual(first.evaluated, second.evaluated)
        self.assertGreaterEqual(first.completed_depth, 1)
        self.assertLessEqual(first.evaluated, 50)
        self.assertEqual(pos.move_count, 1)

    def test_invalid_inputs(self):
        failures = [
            lambda: spreat.Board(0),
            lambda: spreat.Position(1, 1),
            lambda: spreat.Position(1, 2).play(100),
            lambda: spreat.Position(1, 2).play(0).play(0),
            lambda: spreat.Position(1, 2).atom_total(2),
            lambda: spreat.Position(1, 2).is_eliminated(2),
            lambda: spreat.Position.from_stable_cells(1, 2, 0, [(1, None)] * 7),
            lambda: spreat.Position.from_stable_cells(1, 2, 0, []),
            lambda: spreat.Position.from_stable_cells(1, 2, 0, [(0, 0)] * 7),
            lambda: spreat.Position.from_stable_cells(1, 2, 0, [(6, 0)] * 7),
            lambda: spreat.Position(1, 2).choose_move("unknown"),
            lambda: spreat.Position(1, 2).choose_move(max_depth=0),
            lambda: spreat.Position(1, 2).choose_move(node_budget=0),
        ]
        for failure in failures:
            with self.subTest(failure=failure), self.assertRaises(ValueError):
                failure()
        with self.assertRaises(IndexError):
            spreat.Board(1).neighbors(100)
        with self.assertRaises(OverflowError):
            spreat.Position(-1, 2)
        self.assertFalse(spreat.Position(1, 2).can_play(100))

    def test_readonly_and_copies(self):
        pos = spreat.Position(1, 2)
        cells = pos.cells
        cells[0] = (1, 0)
        self.assertEqual(pos.cells[0], (0, None))
        with self.assertRaises(AttributeError):
            pos.current_player = 1

    def test_module_version(self):
        self.assertEqual(spreat.__version__, "0.1.0")


if __name__ == "__main__":
    unittest.main()
