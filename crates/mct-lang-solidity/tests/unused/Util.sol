// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

function usedHelper(uint256 x) pure returns (uint256) {
    return sameFileHelper(x) + 1;
}

function sameFileHelper(uint256 x) pure returns (uint256) {
    return x * 2;
}

function globalUnused() pure returns (uint256) {
    return 0;
}

contract Account {
    uint256 public balance;
}

contract LegacyExporter {
    function export() public pure returns (uint256) {
        return 1;
    }
}
