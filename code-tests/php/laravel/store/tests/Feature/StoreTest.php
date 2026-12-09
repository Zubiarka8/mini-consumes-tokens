<?php
namespace Tests\Feature;

use App\Models\Product;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class StoreTest extends TestCase
{
    use RefreshDatabase;

    public function test_browse_and_checkout_then_cancel(): void
    {
        $product = Product::create(['name' => 'PHP book', 'price_cents' => 1200, 'stock' => 3]);
        $this->getJson('/api/products?query=book')->assertOk()->assertJsonCount(1);
        $order = $this->postJson('/api/orders', ['product_id' => $product->id, 'quantity' => 2, 'payment_accepted' => true])
            ->assertCreated()->assertJsonPath('total_cents', 2400)->json('id');
        $this->assertSame(1, $product->fresh()->stock);
        $this->postJson("/api/orders/$order/cancel")->assertOk()->assertJsonPath('status', 'cancelled');
        $this->assertSame(3, $product->fresh()->stock);
        $this->postJson("/api/orders/$order/cancel")->assertUnprocessable();
    }

    public function test_return_and_failed_checkouts(): void
    {
        $product = Product::create(['name' => 'Pen', 'price_cents' => 200, 'stock' => 2]);
        $this->postJson('/api/orders', ['product_id' => $product->id, 'quantity' => 3, 'payment_accepted' => true])->assertUnprocessable();
        $this->postJson('/api/orders', ['product_id' => $product->id, 'quantity' => 1, 'payment_accepted' => false])->assertUnprocessable();
        $this->assertSame(2, $product->fresh()->stock);
        $order = $this->postJson('/api/orders', ['product_id' => $product->id, 'quantity' => 1, 'payment_accepted' => true])->assertCreated()->json('id');
        $this->postJson("/api/orders/$order/return")->assertOk()->assertJsonPath('status', 'returned');
        $this->assertSame(2, $product->fresh()->stock);
    }
}
