import { Injectable, signal } from '@angular/core';

@Injectable({ providedIn: 'root' })
export class AuthService {
  readonly token = signal<string | null>(null);

  isAdmin(): boolean {
    return this.token() !== null;
  }
}
