import pygame
from game.counter import Counter

class GameScene:
    def __init__(self):
        self.screen = pygame.display.set_mode((400, 300))
        self.counter = Counter()
        self.font = pygame.font.Font(None, 36)

    def handle_event(self, event):
        if event.type == pygame.KEYDOWN:
            if event.key == pygame.K_SPACE:
                self.counter.increment()
            elif event.key == pygame.K_r:
                self.counter.reset()

    def draw(self):
        self.screen.fill((240, 240, 240))
        text = self.font.render(f"Count: {self.counter.value}", True, (20, 20, 20))
        self.screen.blit(text, (24, 24))
        pygame.display.flip()
