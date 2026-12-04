// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

interface Walkable {
    function walk(uint256 steps) external returns (uint256);
}
