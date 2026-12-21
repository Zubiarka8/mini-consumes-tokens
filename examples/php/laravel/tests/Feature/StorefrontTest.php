<?php

namespace Tests\Feature;

use App\Mail\OrderConfirmation;
use App\Models\Order;
use App\Models\Product;
use App\Models\ReturnRequest;
use App\Models\User;
use App\Services\CartService;
use App\Services\PaymentGateway;
use App\Services\ReturnService;
use Database\Seeders\DatabaseSeeder;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Mail;
use Tests\TestCase;

class StorefrontTest extends TestCase
{
    use RefreshDatabase;

    private const PASSWORD = '12345678';

    protected function setUp(): void
    {
        parent::setUp();
        config(['app.env' => 'testing']);
        putenv('STORE_SEED_PASSWORD='.self::PASSWORD);
        $this->seed(DatabaseSeeder::class);
    }

    private function user(string $email): User
    {
        return User::where('email', 'like', "{$email}%@storefront.example")->firstOrFail();
    }

    private function product(string $slug): Product
    {
        return Product::where('slug', $slug)->firstOrFail();
    }

    private function checkout(User $user, string $key, string $card = PaymentGateway::TEST_CARD, ?string $coupon = null)
    {
        return $this->actingAs($user)->post('/checkout', [
            'address_id' => $user->addresses()->first()->id, 'card' => $card, 'idempotency_key' => $key, 'coupon' => $coupon,
        ]);
    }

    public function test_catalog_search_filters_and_paginates(): void
    {
        $this->get('/?q=mug')->assertOk()->assertSee('Enamel Mug')->assertDontSee('Fountain Pen');
        $this->get('/?in_stock=1&category=stationery')->assertDontSee('Brass Pencil Case');
        $this->get('/')->assertSee('page=2');
        $this->get('/?q=zzz')->assertSee('No products match');
    }

    public function test_product_page_and_error_pages(): void
    {
        $this->get('/products/enamel-mug')->assertOk()->assertSee('White enamel mug');
        $this->get('/products/missing')->assertNotFound()->assertSee('Page not found');
        $this->get('/orders')->assertRedirect('/login');
    }

    public function test_registration_enforces_digit_password_and_unique_email(): void
    {
        $this->post('/register', ['name' => 'Eve', 'email' => 'eve@example.com', 'password' => 'abcdefgh', 'password_confirmation' => 'abcdefgh'])
            ->assertSessionHasErrors(['password' => 'Use 8 to 64 digits (0-9) only: no letters, spaces or symbols.']);
        $this->post('/register', ['name' => 'Eve', 'email' => 'alice@storefront.example', 'password' => self::PASSWORD, 'password_confirmation' => self::PASSWORD])
            ->assertSessionHasErrors('email');
        $this->post('/register', ['name' => 'Eve', 'email' => 'eve@example.com', 'password' => '00001234', 'password_confirmation' => '00001234'])->assertRedirect('/');
        $this->assertAuthenticated();
    }

    public function test_login_failures_share_one_generic_message(): void
    {
        $unknown = $this->post('/login', ['email' => 'nobody@example.com', 'password' => self::PASSWORD]);
        $wrong = $this->post('/login', ['email' => 'alice@storefront.example', 'password' => '99999999']);
        $unknown->assertSessionHasErrors(['form' => 'Email or password is incorrect.']);
        $wrong->assertSessionHasErrors(['form' => 'Email or password is incorrect.']);
        $this->post('/login', ['email' => 'not-an-email', 'password' => ''])->assertSessionHasErrors(['email', 'password']);
        $this->post('/login', ['email' => 'alice@storefront.example', 'password' => self::PASSWORD])->assertRedirect('/');
    }

    public function test_cart_rejects_stock_members_only_and_bad_quantities(): void
    {
        $this->post('/cart/'.$this->product('enamel-mug')->slug, ['quantity' => 31])->assertSessionHasErrors('quantity');
        $this->post('/cart/archival-ink-set', ['quantity' => 1])->assertSessionHasErrors(['quantity' => 'Archival Ink Set is for members only. Join a plan to buy it.']);
        $this->post('/cart/enamel-mug', ['quantity' => 'x'])->assertSessionHasErrors('quantity');
        $this->post('/cart/enamel-mug', ['quantity' => 2])->assertSessionHas('status');
        $this->get('/cart')->assertSee('Enamel Mug');
    }

    public function test_guest_cart_merges_into_account_cart_capped_at_stock(): void
    {
        $alice = $this->user('alice');
        app(CartService::class)->set($alice, $this->product('compact-tent'), 2);
        $this->post('/cart/compact-tent', ['quantity' => 2]);
        $this->post('/cart/enamel-mug', ['quantity' => 3]);
        $this->post('/login', ['email' => $alice->email, 'password' => self::PASSWORD]);
        $this->assertEquals([$this->product('compact-tent')->id => 2, $this->product('enamel-mug')->id => 3], $alice->cartItems()->pluck('quantity', 'product_id')->all());
    }

    public function test_favorites_are_per_account(): void
    {
        $this->post('/favorites/enamel-mug')->assertRedirect('/login');
        $this->actingAs($this->user('alice'))->post('/favorites/enamel-mug');
        $this->get('/favorites')->assertSee('Enamel Mug');
        $this->actingAs($this->user('bruno'))->get('/favorites')->assertDontSee('Enamel Mug');
        $this->actingAs($this->user('alice'))->delete('/favorites/enamel-mug');
        $this->get('/favorites')->assertSee('no favorites');
    }

    public function test_checkout_places_order_and_retry_returns_the_first_order(): void
    {
        Mail::fake();
        $alice = $this->user('alice');
        app(CartService::class)->set($alice, $this->product('enamel-mug'), 2);
        $stock = $this->product('enamel-mug')->stock;
        $this->checkout($alice, 'key-1')->assertRedirect();
        $this->checkout($alice, 'key-1');
        $this->assertSame(1, Order::where('idempotency_key', 'key-1')->count());
        $this->assertSame($stock - 2, $this->product('enamel-mug')->stock);
        Mail::assertSent(OrderConfirmation::class, 1);
    }

    public function test_declined_payment_rolls_everything_back(): void
    {
        Mail::fake();
        $alice = $this->user('alice');
        app(CartService::class)->set($alice, $this->product('enamel-mug'), 2);
        $stock = $this->product('enamel-mug')->stock;
        $count = Order::count();
        $this->checkout($alice, 'key-2', PaymentGateway::DECLINED_CARD)->assertSessionHasErrors('card');
        $this->assertSame($count, Order::count());
        $this->assertSame($stock, $this->product('enamel-mug')->stock);
        $this->assertSame(1, $alice->cartItems()->count());
        Mail::assertNothingSent();
    }

    public function test_coupon_rejections_have_their_own_messages(): void
    {
        $alice = $this->user('alice');
        app(CartService::class)->set($alice, $this->product('enamel-mug'), 1);
        foreach (['NOPE' => 'does not exist', 'EXPIRED5' => 'expired', 'PLUS15' => 'members only', 'BIG20' => 'Spend at least'] as $code => $message) {
            $this->checkout($alice, "c-{$code}", coupon: $code)->assertSessionHasErrors(['coupon']);
            $this->assertStringContainsString($message, session('errors')->first('coupon'));
        }
        $this->checkout($alice, 'c-ok', coupon: 'WELCOME10')->assertSessionHasNoErrors();
        app(CartService::class)->set($alice, $this->product('enamel-mug'), 1);
        $this->checkout($alice, 'c-twice', coupon: 'WELCOME10')->assertSessionHasErrors(['coupon' => 'You have already used that coupon.']);
    }

    public function test_orders_are_private_but_visible_to_support(): void
    {
        $order = Order::where('idempotency_key', 'seed-order-1')->firstOrFail();
        $this->actingAs($this->user('bruno'))->get("/orders/{$order->id}")->assertForbidden();
        $this->actingAs($this->user('sam'))->get("/orders/{$order->id}")->assertOk();
        $this->actingAs($this->user('alice'))->get("/orders/{$order->id}")->assertOk()->assertSee($order->number);
        $this->actingAs($this->user('alice'))->get('/admin')->assertForbidden();
    }

    public function test_shipment_transitions_cancellation_and_stock_release(): void
    {
        $alice = $this->user('alice');
        app(CartService::class)->set($alice, $this->product('enamel-mug'), 1);
        $stock = $this->product('enamel-mug')->stock;
        $this->checkout($alice, 'ship-1');
        $order = Order::where('idempotency_key', 'ship-1')->firstOrFail();
        $sam = $this->user('sam');
        $this->actingAs($sam)->post("/admin/orders/{$order->id}/shipment", ['status' => 'delivered'])->assertSessionHasErrors('form');
        $this->post("/admin/orders/{$order->id}/shipment", ['status' => 'packed'])->assertSessionHasNoErrors();
        $this->post("/admin/orders/{$order->id}/shipment", ['status' => 'in_transit']);
        $this->assertNotNull($order->fresh()->tracking_number);
        $this->actingAs($alice)->post("/orders/{$order->id}/cancel")->assertSessionHasErrors('form');
        $this->assertCount(3, $order->fresh()->events);

        app(CartService::class)->set($alice, $this->product('enamel-mug'), 1);
        $this->checkout($alice, 'ship-2');
        $second = Order::where('idempotency_key', 'ship-2')->firstOrFail();
        $this->post("/orders/{$second->id}/cancel")->assertSessionHas('status');
        $this->assertSame($second->total_cents, $second->fresh()->refunded_cents);
        $this->assertSame($stock - 1, $this->product('enamel-mug')->stock);
        $this->assertSame(['sale', 'sale', 'sale', 'cancellation'], \App\Models\StockMovement::where('product_id', $this->product('enamel-mug')->id)->whereIn('reason', ['sale', 'cancellation'])->orderBy('id')->pluck('reason')->all());
    }

    public function test_manager_restocks_and_stock_never_goes_negative(): void
    {
        $this->actingAs($this->user('sam'))->post('/admin/products/enamel-mug/restock', ['quantity' => 5])->assertForbidden();
        $this->actingAs($this->user('maria'))->post('/admin/products/brass-pencil-case/restock', ['quantity' => 5])->assertSessionHas('status');
        $this->assertSame(5, $this->product('brass-pencil-case')->stock);
        $this->post('/admin/products/enamel-mug/restock', ['quantity' => 0])->assertSessionHasErrors('quantity');
        $this->expectException(\App\Support\StoreException::class);
        app(\App\Services\InventoryService::class)->adjust($this->product('compact-tent'), -99, 'sale');
    }

    public function test_partial_return_is_pro_rata_with_fee_and_approval_restocks(): void
    {
        $alice = $this->user('alice');
        $order = Order::where('idempotency_key', 'seed-order-1')->firstOrFail();
        $item = $order->items()->where('name', 'Enamel Mug')->firstOrFail();
        $this->actingAs($alice)->post("/orders/{$order->id}/returns", ['quantities' => [$item->id => 3]])->assertSessionHasErrors('quantity_'.$item->id);
        $this->post("/orders/{$order->id}/returns", ['quantities' => [$item->id => 1]])->assertSessionHasNoErrors();
        $request = ReturnRequest::firstOrFail();
        // 1200 gross, no discount on the seed order, 10% restocking fee from policy v2 stored on the order.
        $this->assertSame(1080, $request->refund_cents);
        $stock = $this->product('enamel-mug')->stock;
        $this->actingAs($this->user('sam'))->post("/admin/returns/{$request->id}", ['decision' => 'approve'])->assertForbidden();
        $this->actingAs($this->user('maria'))->post("/admin/returns/{$request->id}", ['decision' => 'approve']);
        $this->assertSame($stock + 1, $this->product('enamel-mug')->stock);
        $this->assertSame(1080, $order->fresh()->refunded_cents);
        $this->expectException(\App\Support\StoreException::class);
        app(ReturnService::class)->approve($request->fresh());
    }

    public function test_return_is_refused_for_orders_that_are_not_delivered(): void
    {
        $alice = $this->user('alice');
        app(CartService::class)->set($alice, $this->product('enamel-mug'), 1);
        $this->checkout($alice, 'ret-1');
        $order = Order::where('idempotency_key', 'ret-1')->firstOrFail();
        $this->post("/orders/{$order->id}/returns", ['quantities' => [$order->items->first()->id => 1]])->assertSessionHasErrors('form');
    }

    public function test_membership_unlocks_members_only_products_and_discount(): void
    {
        $this->actingAs($this->user('bruno'))->post('/cart/archival-ink-set', ['quantity' => 1])->assertSessionHasNoErrors();
        $quote = app(\App\Services\PricingService::class)->quote(app(CartService::class)->lines($this->user('bruno')), $this->user('bruno'));
        $this->assertSame(340, $quote['discount']);
        $this->assertSame(0, $quote['shipping']);
        $alice = $this->user('alice');
        $this->actingAs($alice)->post('/membership/1', ['card' => '12'])->assertSessionHasErrors('card');
        $this->post('/membership/1', ['card' => PaymentGateway::TEST_CARD])->assertSessionHas('status');
        $this->assertNotNull($alice->fresh()->activeMembership());
    }

    public function test_address_default_is_exclusive(): void
    {
        $alice = $this->user('alice');
        $this->actingAs($alice)->post('/profile/addresses', ['label' => 'Work', 'recipient' => 'Alice', 'line1' => '2 Road', 'city' => 'Bilbao', 'postal_code' => '48002']);
        $work = $alice->addresses()->where('label', 'Work')->firstOrFail();
        $this->put("/profile/addresses/{$work->id}/default");
        $this->assertSame(1, $alice->addresses()->where('is_default', true)->count());
        $this->actingAs($this->user('bruno'))->put("/profile/addresses/{$work->id}/default")->assertForbidden();
        $this->post('/profile/addresses', ['label' => ''])->assertSessionHasErrors(['label', 'postal_code']);
    }

    public function test_seeding_twice_changes_nothing(): void
    {
        $products = Product::count();
        $orders = Order::count();
        $this->seed(DatabaseSeeder::class);
        $this->assertSame([$products, $orders], [Product::count(), Order::count()]);
        $this->assertSame(12, $products);
    }
}
