<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('users', function (Blueprint $table) {
            $table->string('role', 16)->default('customer');
        });
        Schema::create('categories', function (Blueprint $table) {
            $table->id();
            $table->string('name');
            $table->string('slug')->unique();
        });
        Schema::create('products', function (Blueprint $table) {
            $table->id();
            $table->foreignId('category_id')->constrained();
            $table->string('name');
            $table->string('slug')->unique();
            $table->text('description');
            $table->unsignedInteger('price_cents');
            $table->unsignedInteger('stock')->default(0);
            $table->boolean('members_only')->default(false);
        });
        Schema::create('product_images', function (Blueprint $table) {
            $table->id();
            $table->foreignId('product_id')->constrained()->cascadeOnDelete();
            $table->unsignedInteger('position');
            $table->string('path');
            $table->string('alt_text');
        });
        Schema::create('stock_movements', function (Blueprint $table) {
            $table->id();
            $table->foreignId('product_id')->constrained();
            $table->integer('delta');
            $table->string('reason', 16); // sale, cancellation, return, restock
            $table->string('reference')->nullable();
            $table->timestamps();
        });
        Schema::create('favorites', function (Blueprint $table) {
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('product_id')->constrained()->cascadeOnDelete();
            $table->primary(['user_id', 'product_id']);
        });
        Schema::create('addresses', function (Blueprint $table) {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->string('label');
            $table->string('recipient');
            $table->string('line1');
            $table->string('city');
            $table->string('postal_code', 16);
            $table->boolean('is_default')->default(false);
        });
        Schema::create('cart_items', function (Blueprint $table) {
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('product_id')->constrained()->cascadeOnDelete();
            $table->unsignedInteger('quantity');
            $table->primary(['user_id', 'product_id']);
        });
        Schema::create('membership_plans', function (Blueprint $table) {
            $table->id();
            $table->string('code')->unique();
            $table->string('name');
            $table->unsignedInteger('monthly_fee_cents');
            $table->unsignedInteger('discount_percent');
            $table->boolean('free_shipping')->default(false);
        });
        Schema::create('memberships', function (Blueprint $table) {
            $table->foreignId('user_id')->primary()->constrained()->cascadeOnDelete();
            $table->foreignId('plan_id')->constrained('membership_plans');
            $table->dateTime('expires_at');
            $table->string('payment_reference');
        });
        Schema::create('coupons', function (Blueprint $table) {
            $table->id();
            $table->string('code')->unique();
            $table->string('kind', 8); // percent | fixed
            $table->unsignedInteger('value');
            $table->unsignedInteger('min_subtotal_cents')->default(0);
            $table->boolean('members_only')->default(false);
            $table->dateTime('valid_from');
            $table->dateTime('valid_until');
            $table->unsignedInteger('max_redemptions')->nullable();
        });
        Schema::create('return_policies', function (Blueprint $table) {
            $table->unsignedInteger('version')->primary();
            $table->unsignedInteger('window_days');
            $table->unsignedInteger('restocking_fee_percent');
            $table->boolean('is_active')->default(false);
            $table->string('summary');
        });
        Schema::create('orders', function (Blueprint $table) {
            $table->id();
            $table->string('number')->nullable()->unique();
            $table->foreignId('user_id')->constrained();
            $table->string('idempotency_key');
            $table->string('status', 16)->default('pending');
            $table->string('ship_to');
            $table->string('coupon_code')->nullable();
            $table->unsignedInteger('subtotal_cents');
            $table->unsignedInteger('discount_cents');
            $table->unsignedInteger('shipping_cents');
            $table->unsignedInteger('total_cents');
            $table->unsignedInteger('refunded_cents')->default(0);
            $table->unsignedInteger('policy_version');
            $table->string('tracking_number')->nullable();
            $table->timestamps();
            $table->unique(['user_id', 'idempotency_key']);
        });
        Schema::create('order_items', function (Blueprint $table) {
            $table->id();
            $table->foreignId('order_id')->constrained()->cascadeOnDelete();
            $table->foreignId('product_id')->constrained();
            $table->string('name');
            $table->unsignedInteger('unit_price_cents');
            $table->unsignedInteger('quantity');
            $table->unsignedInteger('returned_quantity')->default(0);
        });
        Schema::create('coupon_redemptions', function (Blueprint $table) {
            $table->id();
            $table->foreignId('coupon_id')->constrained();
            $table->foreignId('user_id')->constrained();
            $table->foreignId('order_id')->constrained()->cascadeOnDelete();
            $table->unique(['coupon_id', 'user_id']);
        });
        Schema::create('shipment_events', function (Blueprint $table) {
            $table->id();
            $table->foreignId('order_id')->constrained()->cascadeOnDelete();
            $table->string('status', 16);
            $table->string('note')->nullable();
            $table->timestamps();
        });
        Schema::create('return_requests', function (Blueprint $table) {
            $table->id();
            $table->foreignId('order_id')->constrained()->cascadeOnDelete();
            $table->string('status', 16)->default('requested'); // requested | approved | rejected
            $table->unsignedInteger('refund_cents');
            $table->string('reason')->nullable();
            $table->timestamps();
        });
        Schema::create('return_items', function (Blueprint $table) {
            $table->id();
            $table->foreignId('return_request_id')->constrained()->cascadeOnDelete();
            $table->foreignId('order_item_id')->constrained();
            $table->unsignedInteger('quantity');
        });
    }

    public function down(): void
    {
        foreach (['return_items', 'return_requests', 'shipment_events', 'coupon_redemptions', 'order_items', 'orders',
            'return_policies', 'coupons', 'memberships', 'membership_plans', 'cart_items', 'addresses', 'favorites',
            'stock_movements', 'product_images', 'products', 'categories'] as $table) {
            Schema::dropIfExists($table);
        }
        Schema::table('users', fn (Blueprint $table) => $table->dropColumn('role'));
    }
};
