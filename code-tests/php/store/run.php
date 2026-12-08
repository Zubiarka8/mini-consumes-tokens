<?php
declare(strict_types=1);
require __DIR__ . '/bootstrap.php';

use Store\Cart\Cart;
use Store\Catalog\InMemoryProducts;
use Store\Catalog\Product;
use Store\Inventory\Stock;
use Store\Order\Checkout;
use Store\Payment\FakePaymentGateway;
use Store\Reporting\SalesReport;

$products = new InMemoryProducts([new Product('book', 'PHP book', 1200), new Product('pen', 'Pen', 200)]);
$command = $argv[1] ?? 'products';
if ($command === 'products') {
    foreach ($products->search($argv[2] ?? '') as $product) {
        printf("%s: %d cents\n", $product->name, $product->priceCents);
    }
} elseif ($command === 'demo-order') {
    $cart = new Cart();
    $cart->add($products->get('book'), 2);
    $checkout = new Checkout(new Stock(['book' => 3]), new FakePaymentGateway());
    $order = $checkout->place($cart);
    printf("Order %s: %d cents\n", $order->status, (new SalesReport())->totalCents([$order]));
} else {
    fwrite(STDERR, "Usage: php run.php [products [query]|demo-order]\n");
    exit(1);
}
