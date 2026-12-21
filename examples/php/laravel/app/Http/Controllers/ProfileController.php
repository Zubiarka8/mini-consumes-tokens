<?php

namespace App\Http\Controllers;

use App\Models\Address;
use App\Support\Rules;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;
use Illuminate\View\View;

class ProfileController extends Controller
{
    public function show(Request $request): View
    {
        return view('account.profile', ['user' => $request->user()->load('addresses', 'membership.plan')]);
    }

    public function updatePassword(Request $request): RedirectResponse
    {
        $data = $request->validate(['password' => ['required', 'regex:'.Rules::PASSWORD_PATTERN, 'confirmed']],
            ['password.regex' => Rules::PASSWORD_MESSAGE, 'password.confirmed' => 'The two passwords do not match.', 'password.required' => 'Enter a password.']);
        $request->user()->update(['password' => $data['password']]);

        return back()->with('status', 'Password changed.');
    }

    public function storeAddress(Request $request): RedirectResponse
    {
        $data = $request->validate([
            'label' => 'required|string|max:40', 'recipient' => 'required|string|max:80', 'line1' => 'required|string|max:120',
            'city' => 'required|string|max:80', 'postal_code' => ['required', 'regex:/^[0-9A-Za-z -]{3,10}$/'],
        ], ['*.required' => 'This field is required.', 'postal_code.regex' => 'Enter a postal code of 3 to 10 letters or digits.']);
        $user = $request->user();
        // The first address becomes the default so a customer always has exactly one.
        $user->addresses()->create($data + ['is_default' => ! $user->addresses()->exists()]);

        return back()->with('status', 'Address saved.');
    }

    public function makeDefault(Request $request, Address $address): RedirectResponse
    {
        abort_unless($address->user_id === $request->user()->id, 403);
        DB::transaction(function () use ($request, $address) {
            $request->user()->addresses()->update(['is_default' => false]);
            $address->update(['is_default' => true]);
        });

        return back()->with('status', 'Default address updated.');
    }
}
