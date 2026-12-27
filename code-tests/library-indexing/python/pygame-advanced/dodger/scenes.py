import pygame

from .scoring import HighScores, score_for
from .settings import HEIGHT, SPAWN_EVENT, SPAWN_EVERY_MS, WIDTH
from .sprites import Player, Rock


class Scene:
    """One screen of the game; the manager forwards events and frames to it."""

    def __init__(self, manager):
        self.manager = manager

    def handle_event(self, event):
        pass

    def update(self, dt):
        pass

    def draw(self, screen):
        pass


class TitleScene(Scene):
    def handle_event(self, event):
        if event.type == pygame.KEYDOWN and event.key == pygame.K_SPACE:
            self.manager.go_to(PlayScene(self.manager))

    def draw(self, screen):
        screen.fill("black")
        self.manager.write(screen, "Press space", (WIDTH // 2, HEIGHT // 2))


class PlayScene(Scene):
    def __init__(self, manager):
        super().__init__(manager)
        self.all_sprites = pygame.sprite.Group()
        self.rocks = pygame.sprite.Group()
        self.player = Player(self.all_sprites)
        self.elapsed = 0.0
        self.dodged = 0
        pygame.time.set_timer(SPAWN_EVENT, SPAWN_EVERY_MS)

    def handle_event(self, event):
        if event.type == SPAWN_EVENT:
            Rock(self.all_sprites, self.rocks)

    def update(self, dt):
        self.elapsed += dt
        before = len(self.rocks)
        self.all_sprites.update(dt, pygame.key.get_pressed())
        self.dodged += before - len(self.rocks)
        if pygame.sprite.spritecollide(self.player, self.rocks, dokill=False):
            pygame.time.set_timer(SPAWN_EVENT, 0)
            self.manager.go_to(GameOverScene(self.manager, score_for(self.elapsed, self.dodged)))

    def draw(self, screen):
        screen.fill("black")
        self.all_sprites.draw(screen)


class GameOverScene(Scene):
    def __init__(self, manager, score):
        super().__init__(manager)
        self.score = score
        self.best = HighScores(manager.scores_path).record(score)[0]

    def handle_event(self, event):
        if event.type == pygame.KEYDOWN and event.key == pygame.K_RETURN:
            self.manager.go_to(TitleScene(self.manager))

    def draw(self, screen):
        screen.fill("darkred")
        self.manager.write(screen, f"Score {self.score} - best {self.best}", (WIDTH // 2, HEIGHT // 2))
