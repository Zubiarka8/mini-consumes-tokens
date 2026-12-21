<?php

namespace Database\Seeders;

use App\Models\Address;
use App\Models\Category;
use App\Models\Coupon;
use App\Models\Membership;
use App\Models\MembershipPlan;
use App\Models\Order;
use App\Models\Product;
use App\Models\ReturnPolicy;
use App\Models\User;
use App\Services\CartService;
use App\Services\CheckoutService;
use App\Services\InventoryService;
use App\Services\PaymentGateway;
use App\Services\ShippingService;
use App\Support\Rules;
use App\Support\StoreException;
use Illuminate\Database\Seeder;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Str;

/** Deterministic fictional data. Safe to run repeatedly; it also resets the demo passwords. */
class DatabaseSeeder extends Seeder
{
    public const CATALOG = [
        'Stationery' => [['Dot Grid Notebook', 550, 40, false], ['Fountain Pen', 2800, 12, false], ['Brass Pencil Case', 1990, 0, false], ['Archival Ink Set', 3400, 6, true]],
        'Kitchen' => [['Enamel Mug', 1200, 30, false], ['Pour-over Kettle', 4850, 8, false], ['Walnut Cutting Board', 3900, 5, false], ['Copper Saucepan', 12900, 3, true]],
        'Outdoors' => [['Trail Water Bottle', 1600, 25, false], ['Wool Beanie', 2200, 18, false], ['Compact Tent', 18900, 2, false], ['Field Binoculars', 9500, 4, false]],
    ];
    // Alt text per bundled photo in gallery order; credits are in public/img/photos/CREDITS.md.
    public const PHOTOS = [
        'dot-grid-notebook' => ['Close-up of a spiral notebook binding', 'Hand writing in an open notebook'],
        'fountain-pen' => ['Close-up of a two-tone fountain pen nib', 'Fountain pen writing on paper'],
        'brass-pencil-case' => ['Assorted school pencil cases', 'Pencil case filled with pencils'],
        'archival-ink-set' => ['Old glass inkwell', 'Decorative metal inkwell'],
        'enamel-mug' => ['White enamel mug', 'Enamel mug on a table'],
        'pour-over-kettle' => ['Cast iron tea kettle', 'Pour-over coffee setup with a kettle'],
        'walnut-cutting-board' => ['Wooden cutting board', 'Chopping onions on a wooden cutting board'],
        'trail-water-bottle' => ['Several reusable water bottles'],
        'wool-beanie' => ['Knit cap with a matching loop scarf', 'Knit cap with a neck warmer'],
        'compact-tent' => ['Dome tent at a lakeside campsite', 'Tent pitched beside a mountain trail'],
        'field-binoculars' => ['Pair of binoculars', 'Compact 8x30 binoculars'],
    ];
    public const USERS = [
        ['maria.manager@storefront.example', 'Maria', User::MANAGER, null],
        ['sam.support@storefront.example', 'Sam', User::SUPPORT, null],
        ['alice@storefront.example', 'Alice', User::CUSTOMER, null],
        ['bruno@storefront.example', 'Bruno', User::CUSTOMER, 'plus'],
    ];
    public const EPOCH = '2026-01-01 00:00:00';
    public const FAR_FUTURE = '2030-01-01 00:00:00';

    /** The demo password is set before seeding: `STORE_SEED_PASSWORD` or the generated all-digit one. */
    public ?string $generatedPassword = null;

    public function run(): void
    {
        $password = env('STORE_SEED_PASSWORD');
        if ($password === null || $password === '') {
            $password = $this->generatedPassword = implode('', array_map(fn () => random_int(0, 9), range(1, 12)));
        } elseif ($message = Rules::passwordError($password)) {
            throw new StoreException($message, 'password');
        }
        DB::transaction(function () use ($password) {
            foreach (self::CATALOG as $categoryName => $items) {
                $category = Category::updateOrCreate(['slug' => Str::slug($categoryName)], ['name' => $categoryName]);
                foreach ($items as [$name, $price, $stock, $membersOnly]) {
                    $this->seedProduct($category, $categoryName, $name, $price, $stock, $membersOnly);
                }
            }
            $this->seedPromotions();
            foreach (self::USERS as [$email, $name, $role, $plan]) {
                $this->seedUser($email, $name, $role, $plan, $password);
            }
        });
        $this->seedSampleOrder();
        if ($this->generatedPassword) {
            $this->command?->info("Generated demo password (shown once): {$this->generatedPassword}");
        }
    }

    private function seedProduct(Category $category, string $categoryName, string $name, int $price, int $stock, bool $membersOnly): void
    {
        $slug = Str::slug($name);
        // Prices and descriptions are refreshed; stock stays with the movement ledger.
        $product = Product::updateOrCreate(['slug' => $slug], [
            'category_id' => $category->id, 'name' => $name, 'price_cents' => $price, 'members_only' => $membersOnly,
            'description' => "{$name}, part of our ".strtolower($categoryName).' range.',
        ]);
        if ($product->wasRecentlyCreated && $stock > 0) {
            app(InventoryService::class)->adjust($product, $stock, 'restock', 'seed');
        }
        $product->images()->delete();
        foreach (self::PHOTOS[$slug] ?? [] as $position => $alt) {
            $product->images()->create(['position' => $position, 'path' => 'img/photos/'.$slug.'-'.($position + 1).'.jpg', 'alt_text' => $alt]);
        }
    }

    private function seedPromotions(): void
    {
        foreach ([['basic', 'Basic', 399, 5, false], ['plus', 'Plus', 799, 10, true]] as [$code, $name, $fee, $percent, $free]) {
            MembershipPlan::updateOrCreate(['code' => $code], ['name' => $name, 'monthly_fee_cents' => $fee, 'discount_percent' => $percent, 'free_shipping' => $free]);
        }
        // `value` is a percent for percent coupons and whole currency units for fixed ones.
        foreach ([['WELCOME10', 'percent', 10, 0, false, self::FAR_FUTURE, null], ['PLUS15', 'percent', 15, 0, true, self::FAR_FUTURE, null],
            ['BIG20', 'fixed', 20, 10000, false, self::FAR_FUTURE, 500], ['EXPIRED5', 'fixed', 5, 0, false, '2026-01-31 00:00:00', null]] as [$code, $kind, $value, $minimum, $members, $until, $limit]) {
            Coupon::updateOrCreate(['code' => $code], ['kind' => $kind, 'value' => $value, 'min_subtotal_cents' => $minimum, 'members_only' => $members,
                'valid_from' => self::EPOCH, 'valid_until' => $until, 'max_redemptions' => $limit]);
        }
        foreach ([[1, 14, 0, false, 'Unused items can be returned within 14 days of delivery.'], [2, 30, 10, true, 'Return within 30 days of delivery; a 10% restocking fee applies.']] as [$version, $days, $fee, $active, $summary]) {
            ReturnPolicy::updateOrCreate(['version' => $version], ['window_days' => $days, 'restocking_fee_percent' => $fee, 'is_active' => $active, 'summary' => $summary]);
        }
    }

    private function seedUser(string $email, string $name, string $role, ?string $planCode, string $password): void
    {
        $user = User::updateOrCreate(['email' => $email], ['name' => $name, 'role' => $role, 'password' => $password]);
        if (! $user->addresses()->exists()) {
            $user->addresses()->create(['label' => 'Home', 'recipient' => "{$name} Example", 'line1' => '1 Example Street', 'city' => 'Bilbao', 'postal_code' => '48001', 'is_default' => true]);
        }
        if ($planCode) {
            Membership::updateOrCreate(['user_id' => $user->id], ['plan_id' => MembershipPlan::where('code', $planCode)->value('id'),
                'expires_at' => self::FAR_FUTURE, 'payment_reference' => 'SEED']);
        }
    }

    /** A delivered order so a return can be tried at once; the fixed key makes it idempotent. */
    private function seedSampleOrder(): void
    {
        $alice = User::where('email', 'alice@storefront.example')->firstOrFail();
        if (Order::where(['user_id' => $alice->id, 'idempotency_key' => 'seed-order-1'])->exists()) {
            return;
        }
        $cart = app(CartService::class);
        foreach (['dot-grid-notebook', 'enamel-mug'] as $slug) {
            $cart->set($alice, Product::where('slug', $slug)->firstOrFail(), 2);
        }
        $order = app(CheckoutService::class)->placeOrder($alice, $alice->addresses()->firstOrFail(), PaymentGateway::TEST_CARD, 'seed-order-1');
        $shipping = app(ShippingService::class);
        foreach ([Order::PACKED, Order::IN_TRANSIT, Order::DELIVERED] as $status) {
            $shipping->advance($order, $status, 'Seed data');
        }
    }
}
