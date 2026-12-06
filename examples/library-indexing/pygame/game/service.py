import pygame
from app import start
from game.scene import GameScene

def run(settings):
    start()
    pygame.display.set_caption(settings["title"])
    scene = GameScene()
    clock = pygame.time.Clock()
    running = True
    try:
        while running:
            for event in pygame.event.get():
                if event.type == pygame.QUIT:
                    running = False
                else:
                    scene.handle_event(event)
            scene.draw()
            clock.tick(60)
    finally:
        pygame.quit()
