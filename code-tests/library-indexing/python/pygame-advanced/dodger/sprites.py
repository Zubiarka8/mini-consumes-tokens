import random

import pygame

from .settings import HEIGHT, PLAYER_SPEED, ROCK_SPEED, WIDTH


class Player(pygame.sprite.Sprite):
    def __init__(self, *groups):
        super().__init__(*groups)
        self.image = pygame.Surface((40, 24))
        self.image.fill("dodgerblue")
        self.rect = self.image.get_rect(midbottom=(WIDTH // 2, HEIGHT - 16))

    def update(self, dt, keys):
        direction = keys[pygame.K_RIGHT] - keys[pygame.K_LEFT]
        self.rect.x += round(direction * PLAYER_SPEED * dt)
        self.rect.clamp_ip(pygame.Rect(0, 0, WIDTH, HEIGHT))


class Rock(pygame.sprite.Sprite):
    def __init__(self, *groups):
        super().__init__(*groups)
        size = random.randint(16, 40)
        self.image = pygame.Surface((size, size))
        self.image.fill("gray60")
        self.rect = self.image.get_rect(midtop=(random.randrange(WIDTH), -size))
        self.dodged = False

    def update(self, dt, keys):
        self.rect.y += round(ROCK_SPEED * dt)
        if self.rect.top > HEIGHT:
            self.dodged = True
            self.kill()
