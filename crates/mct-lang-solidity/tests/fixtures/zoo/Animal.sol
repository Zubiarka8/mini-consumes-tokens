// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

abstract contract Animal {
    string public name;

    constructor(string memory initial) {
        name = initial;
    }

    function speak() public view virtual returns (string memory) {
        return name;
    }
}
