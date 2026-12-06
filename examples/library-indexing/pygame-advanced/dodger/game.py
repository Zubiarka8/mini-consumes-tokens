from pathlib import Path

import pygame

from .scenes import TitleScene
from .settings import FPS, HEIGHT, WIDTH


class Game:
    def __init__(self, scores_path=Path.home() / ".dodger-scores.json"):
        pygame.init()
        pygame.display.set_caption("Dodger")
        self.screen = pygame.display.set_mode((WIDTH, HEIGHT))
        self.clock = pygame.time.Clock()
        self.font = pygame.font.Font(None, 36)
        self.scores_path = scores_path
        self.scene = TitleScene(self)
        self.running = True

    def go_to(self, scene):
        self.scene = scene

    def write(self, screen, message, center):
        label = self.font.render(message, True, "white")
        screen.blit(label, label.get_rect(center=center))

    def run(self):
        while self.running:
            dt = self.clock.tick(FPS) / 1000
            for event in pygame.event.get():
                if event.type == pygame.QUIT:
                    self.running = False
                else:
                    self.scene.handle_event(event)
            self.scene.update(dt)
            self.scene.draw(self.screen)
            pygame.display.flip()
        pygame.quit()
