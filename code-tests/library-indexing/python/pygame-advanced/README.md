# Advanced Pygame indexing example

A small scene-based game: a `Game` loop with `pygame.time.Clock`, title, play
and game-over scenes that share a `Scene` base, `pygame.sprite.Sprite`
subclasses in `pygame.sprite.Group`s, a custom event made by
`pygame.event.custom_type()` and fired by `pygame.time.set_timer`, collisions
from `spritecollide`, and pygame-free scoring in `dodger/scoring.py`.

```sh
python -m pip install -r requirements.txt
python -m unittest discover -s tests
```

`tests/test_scoring.py` needs no pygame and no display. `tests/test_indexing.py`
needs `mct-cli` (built at the repository root, or set `MCT_CLI`). It pins these
findings:

- `self.scene.handle_event(...)` lists every scene as a candidate, and
  `self.scene.update(dt)` also lists the sprites' `update`.
- `self.all_sprites.update(...)` and `self.all_sprites.draw(...)` call pygame's
  `Group` methods but list the project's `update` and `draw` methods.
- An inherited `Sprite` method (`self.kill()`) is unresolved.
- The scenes are `extends` children of `Scene`; `Player` extends `Sprite`,
  unresolved.
