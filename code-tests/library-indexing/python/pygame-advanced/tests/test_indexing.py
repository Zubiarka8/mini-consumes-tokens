"""Integration test for the advanced Pygame project's indexing."""
import sys
from pathlib import Path
import unittest

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROJECT.parent))
from indexing_test_helper import check_index, index_project  # noqa: E402


class IndexingTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.call = staticmethod(index_project(PROJECT))

    def test_play_scene_scores_through_the_scoring_module(self):
        check_index(PROJECT, "find_references", {"symbol": "score_for"},
                    "dodger/scenes.py,55,60,python,update,calls,score_for,1,resolved,declared,1,dodger/scoring.py:6",
                    "dodger/scenes.py", "dodger/scoring.py")

    def test_scene_dispatch_is_ambiguous_across_scenes_and_sprites(self):
        calls = self.call("find_calls", {"function": "run"})
        # `self.scene.handle_event(event)`: every Scene subclass is a candidate.
        self.assertIn('dodger/game.py,34,32,python,run,calls,handle_event,1,ambiguous,candidates,4,"dodger/scenes.py:14 in Scene,', calls)
        # Negative case: `self.scene.update(dt)` also lists the sprites' `update`.
        self.assertIn('dodger/game.py,35,24,python,run,calls,update,1,ambiguous,candidates,4,"dodger/scenes.py:17 in Scene, dodger/scenes.py:48 in PlayScene, dodger/sprites.py:15 in Player,', calls)
        self.assertIn("dodger/game.py,29,29,python,run,calls,tick,1,unresolved,", calls)

    def test_group_methods_land_on_project_methods(self):
        # Negative cases: `Group.update` and `Group.draw` are pygame's, yet the
        # calls list the project's same-named methods.
        self.assertIn('dodger/scenes.py,51,26,python,update,calls,update,1,ambiguous,candidates,4,"L17 in Scene,',
                      self.call("find_references", {"symbol": "update"}))
        self.assertIn('dodger/scenes.py,59,26,python,draw,calls,draw,1,ambiguous,candidates,4,"L20 in Scene,',
                      self.call("find_references", {"symbol": "draw"}))
        # `self.kill()` is inherited from Sprite: no project target.
        self.assertIn("dodger/sprites.py,34,18,python,update,calls,kill,1,unresolved,",
                      self.call("find_references", {"symbol": "kill"}))

    def test_manager_calls_and_custom_events(self):
        self.assertIn("dodger/scenes.py,27,26,python,handle_event,calls,go_to,1,resolved,name,1,dodger/game.py:20 in Game",
                      self.call("find_references", {"symbol": "go_to"}))
        spawn = self.call("find_references", {"symbol": "SPAWN_EVENT"})
        self.assertIn("dodger/scenes.py,42,31,python,__init__,references,SPAWN_EVENT,1,resolved,declared,1,dodger/settings.py:7", spawn)
        self.assertIn("dodger/scenes.py,46,13,python,handle_event,calls,Rock,1,resolved,declared,1,dodger/sprites.py:21",
                      self.call("find_references", {"symbol": "Rock"}))

    def test_hierarchy_dead_code_and_graph(self):
        children = self.call("type_hierarchy", {"symbol": "Scene"})
        for scene in ("TitleScene", "PlayScene", "GameOverScene"):
            self.assertIn(f",{scene},extends,Scene,resolved,L8", children)
        self.assertIn(",Player,extends,Sprite,unresolved,", self.call("type_hierarchy", {"symbol": "Player"}))
        self.assertIn("detected: 0", self.call("find_dead_code", {"path": "dodger"}))
        graph = self.call("get_dependency_graph", {"module": "main.py"})
        self.assertIn("main.py,dodger/game.py,1", graph)
        self.assertIn("dodger/game.py,dodger/scenes.py,2", graph)


if __name__ == "__main__":
    unittest.main()
