<?php

namespace App\Http\Controllers;

use App\Models\Membership;
use App\Models\MembershipPlan;
use App\Services\PaymentGateway;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\View\View;

class MembershipController extends Controller
{
    public function index(Request $request): View
    {
        return view('membership.index', ['plans' => MembershipPlan::orderBy('monthly_fee_cents')->get(), 'current' => $request->user()?->activeMembership()]);
    }

    public function join(Request $request, MembershipPlan $plan, PaymentGateway $payments): RedirectResponse
    {
        $data = $request->validate(['card' => ['required', 'regex:/^[0-9 ]{16,19}$/']], ['card.*' => 'Enter a 16-digit card number.']);
        $reference = $payments->charge($data['card'], $plan->monthly_fee_cents);
        Membership::updateOrCreate(['user_id' => $request->user()->id],
            ['plan_id' => $plan->id, 'expires_at' => now()->addMonth(), 'payment_reference' => $reference]);

        return redirect()->route('membership.index')->with('status', "You joined {$plan->name}.");
    }
}
