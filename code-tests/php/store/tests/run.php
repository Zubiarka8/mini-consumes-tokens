<?php
declare(strict_types=1);
require __DIR__ . '/../bootstrap.php';

use Store\Cart\Cart;
use Store\Catalog\InMemoryProducts;
use Store\Catalog\Product;
use Store\Inventory\Stock;
use Store\Order\Checkout;
use Store\Payment\FakePaymentGateway;
use Store\Reporting\SalesReport;

function check(bool $condition, string $message): void
{
    if (!$condition) { throw new RuntimeException($message); }
}

function rejects(callable $action, string $exception): void
{
    try { $action(); } catch (Throwable $error) {
        if ($error instanceof $exception) { return; }
        throw $error;
    }
    throw new RuntimeException("Expected $exception");
}

$book = new Product('book', 'PHP book', 1200);
$products = new InMemoryProducts([$book, new Product('pen', 'Pen', 200)]);
check(count($products->search('php')) === 1, 'Search must ignore case');
rejects(fn () => $products->get('missing'), InvalidArgumentException::class);
$cart = new Cart();
rejects(fn () => $cart->add($book, 0), InvalidArgumentException::class);
$cart->add($book, 2);
check($cart->totalCents() === 2400, 'Cart total');
$stock = new Stock(['book' => 3]);
$payment = new FakePaymentGateway();
$checkout = new Checkout($stock, $payment);
$order = $checkout->place($cart);
check($stock->quantity('book') === 1 && $payment->netCents === 2400, 'Checkout');
check((new SalesReport())->totalCents([$order]) === 2400, 'Sales report');
$checkout->cancel($order);
check($order->status === 'cancelled' && $stock->quantity('book') === 3 && $payment->netCents === 0, 'Cancellation');
rejects(fn () => $checkout->cancel($order), LogicException::class);
$returned = $checkout->place($cart);
$checkout->returnOrder($returned);
check($returned->status === 'returned' && $stock->quantity('book') === 3 && $payment->netCents === 0, 'Return');
check((new SalesReport())->totalCents([$order, $returned]) === 0, 'Reversed orders excluded');
$declinedStock = new Stock(['book' => 3]);
$declined = new Checkout($declinedStock, new FakePaymentGateway(false));
rejects(fn () => $declined->place($cart), RuntimeException::class);
check($declinedStock->quantity('book') === 3, 'Declined payment restores stock');
$lowStock = new Stock(['book' => 1]);
rejects(fn () => (new Checkout($lowStock, $payment))->place($cart), RuntimeException::class);
check($lowStock->quantity('book') === 1, 'Failed reservation leaves stock intact');
rejects(fn () => $checkout->place(new Cart()), InvalidArgumentException::class);
echo "Store tests passed\n";
