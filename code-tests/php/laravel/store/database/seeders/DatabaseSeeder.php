<?php
namespace Database\Seeders;

use App\Models\Product;
use Illuminate\Database\Seeder;

class DatabaseSeeder extends Seeder
{
    public function run(): void
    {
        Product::create(['name' => 'PHP book', 'price_cents' => 1200, 'stock' => 5]);
        Product::create(['name' => 'Pen', 'price_cents' => 200, 'stock' => 10]);
    }
}
