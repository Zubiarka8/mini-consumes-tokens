//! Pygame (`pygame`, SDL game library) application patterns through the
//! shared Python parser: sprite subclasses, the event loop, display and
//! clock calls. `Group.update(…)` calls each sprite's `update` at run
//! time; the source shows only a member call, so it is not linked to
//! `Player.update`.

use mct_core::RelationKind::{Calls, Extends, Imports};
use mct_core::SymbolKind;

use crate::libraries::{evidence, module, parse, relation};

const SOURCE: &str = r#"import sys

import pygame
from pygame.locals import K_ESCAPE, KEYDOWN, QUIT

WIDTH, HEIGHT = 640, 480


class Player(pygame.sprite.Sprite):
    def __init__(self, position):
        super().__init__()
        self.image = pygame.Surface((32, 32))
        self.image.fill((200, 50, 50))
        self.rect = self.image.get_rect(center=position)
        self.speed = 4

    def update(self, keys):
        if keys[pygame.K_LEFT]:
            self.rect.x -= self.speed
        if keys[pygame.K_RIGHT]:
            self.rect.x += self.speed


def handle_events():
    for event in pygame.event.get():
        if event.type == QUIT or (event.type == KEYDOWN and event.key == K_ESCAPE):
            return False
    return True


def main():
    pygame.init()
    screen = pygame.display.set_mode((WIDTH, HEIGHT))
    pygame.display.set_caption("Runner")
    clock = pygame.time.Clock()
    player = Player((WIDTH // 2, HEIGHT // 2))
    sprites = pygame.sprite.Group(player)
    running = True
    while running:
        running = handle_events()
        sprites.update(pygame.key.get_pressed())
        screen.fill((0, 0, 0))
        sprites.draw(screen)
        pygame.display.flip()
        clock.tick(60)
    pygame.quit()
    return 0


if __name__ == "__main__":
    sys.exit(main())
"#;

#[test]
fn pygame_sprites_and_game_loop_are_indexed() {
    let parsed = parse("app/runner.py", SOURCE);
    // `pygame.sprite.Sprite` names the `sprite` module.
    assert_eq!(
        module(&parsed, "Player", Extends, "Sprite").as_deref(),
        Some("sprite")
    );
    let update = parsed
        .symbols
        .iter()
        .find(|s| s.name == "update")
        .expect("update");
    assert_eq!(
        (update.kind, update.parent.as_deref()),
        (SymbolKind::Method, Some("Player"))
    );
    // Subsystem calls keep the last module of the dotted path.
    for (from, to, submodule) in [
        ("main", "init", "pygame"),
        ("main", "set_mode", "display"),
        ("main", "set_caption", "display"),
        ("main", "flip", "display"),
        ("main", "Clock", "time"),
        ("main", "Group", "sprite"),
        ("main", "get_pressed", "key"),
        ("main", "quit", "pygame"),
        ("handle_events", "get", "event"),
        ("__init__", "Surface", "pygame"),
    ] {
        assert_eq!(
            module(&parsed, from, Calls, to).as_deref(),
            Some(submodule),
            "{from} -> {to}"
        );
    }
    // The loop's own functions and classes are local calls.
    relation(&parsed, "main", Calls, "handle_events");
    relation(&parsed, "main", Calls, "Player");
    // `sprites.update(…)` and `clock.tick(60)` are member calls with no
    // type claim: nothing links them to `Player.update`.
    for method in ["update", "draw", "tick"] {
        let target = evidence(&parsed, "main", Calls, method).expect("member");
        assert!(target.member && target.qualifier.is_none(), "{method}");
    }
    // Event constants from `pygame.locals` are imports.
    for name in ["K_ESCAPE", "KEYDOWN", "QUIT"] {
        relation(&parsed, "runner", Imports, name);
    }
}
