<p>Thank you! Order {{ $order->number }} is confirmed.</p>
<ul>@foreach ($order->items as $item)<li>{{ $item->quantity }} × {{ $item->name }}</li>@endforeach</ul>
<p>Total {{ \App\Support\Money::format($order->total_cents) }}</p>
