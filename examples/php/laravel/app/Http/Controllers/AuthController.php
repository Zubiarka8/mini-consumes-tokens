<?php

namespace App\Http\Controllers;

use App\Models\User;
use App\Services\CartService;
use App\Support\Rules;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Auth;
use Illuminate\View\View;
use Illuminate\Validation\ValidationException;

class AuthController extends Controller
{
    public function __construct(private CartService $cart)
    {
    }

    public function showRegister(): View
    {
        return view('account.register');
    }

    public function register(Request $request): RedirectResponse
    {
        $data = $request->validate([
            'name' => 'required|string|max:80', 'email' => 'required|email:strict|max:254|unique:users,email',
            'password' => ['required', 'regex:'.Rules::PASSWORD_PATTERN, 'confirmed'],
        ], [
            'name.required' => 'Enter your name.', 'email.required' => 'Enter your email address.',
            'email.email' => 'Enter a valid email address, like name@example.com.',
            'email.unique' => 'An account with that email already exists.',
            'password.required' => 'Enter a password.', 'password.regex' => Rules::PASSWORD_MESSAGE,
            'password.confirmed' => 'The two passwords do not match.',
        ]);

        return $this->signIn($request, User::create($data + ['role' => User::CUSTOMER]), 'Welcome! Your account is ready.');
    }

    public function showLogin(): View
    {
        return view('account.login');
    }

    public function login(Request $request): RedirectResponse
    {
        $credentials = $request->validate(['email' => 'required|email', 'password' => 'required|string'],
            ['email.*' => 'Enter a valid email address, like name@example.com.', 'password.required' => 'Enter your password.']);
        if (! Auth::validate($credentials)) {
            // One generic message: never reveal which part was wrong or whether the account exists.
            throw ValidationException::withMessages(['form' => Rules::GENERIC_LOGIN_ERROR]);
        }

        return $this->signIn($request, User::where('email', $credentials['email'])->firstOrFail(), 'You are signed in.');
    }

    public function logout(Request $request): RedirectResponse
    {
        Auth::logout();
        $request->session()->invalidate();
        $request->session()->regenerateToken();

        return redirect()->route('catalog.index')->with('status', 'You are signed out.');
    }

    private function signIn(Request $request, User $user, string $message): RedirectResponse
    {
        $guest = $this->cart->quantities(null);
        Auth::login($user);
        $request->session()->regenerate();
        if ($guest) {
            $this->cart->mergeGuestInto($user, $guest);
            $request->session()->forget('cart');
        }

        return redirect()->intended(route('catalog.index'))->with('status', $message);
    }
}
