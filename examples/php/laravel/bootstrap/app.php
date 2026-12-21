<?php

use App\Http\Middleware\EnsureRole;
use App\Support\StoreException;
use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use Illuminate\Http\Request;

return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        web: __DIR__.'/../routes/web.php',
        commands: __DIR__.'/../routes/console.php',
        health: '/up',
    )
    ->withMiddleware(function (Middleware $middleware): void {
        $middleware->alias(['role' => EnsureRole::class]);
    })
    ->withExceptions(function (Exceptions $exceptions): void {
        // A rejected business rule keeps the form open, shows the message next to the field and writes nothing.
        $exceptions->render(function (StoreException $e, Request $request) {
            $errors = [($e->field ?? 'form') => $e->getMessage()];

            return $request->expectsJson()
                ? response()->json(['message' => $e->getMessage(), 'errors' => array_map(fn ($m) => [$m], $errors)], 422)
                : back()->withInput($request->except('password', 'password_confirmation', 'card'))->withErrors($errors);
        });
    })->create();
