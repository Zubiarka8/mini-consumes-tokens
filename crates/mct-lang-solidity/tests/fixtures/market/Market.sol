// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import {Base} from "./Base.sol";
import {Fees, Order as Purchase, State, Denied, IVault} from "./Shapes.sol";
import * as Shapes from "./Shapes.sol";

contract Receipt {
    constructor(uint256 id) payable {}
}

contract Market is Base(1) {
    using Fees for uint256;

    uint256 public constant LIMIT = 10;
    IVault private vault;
    mapping(uint256 => Purchase) private orders;

    function buy(uint256 id) external payable whenLive returns (uint256 shares, bytes4 why) {
        if (total > LIMIT) revert Denied(msg.sender);
        shares = vault.deposit{value: Fees.charge(msg.value)}(id);
        orders[id] = Purchase({buyer: msg.sender, state: State.Done});
        why = Denied.selector;
        total += shares;
    }

    function open() external returns (Receipt, Shapes.Order memory last, uint256[] memory list) {
        phase = Phase.Live;
        list = new uint256[](2);
        uint256 fee = Fees.charge(1, Fees.Mode.Scaled);
        bytes memory data = abi.encode(fee);
        last = Shapes.Order(msg.sender, State.Open);
        return (new Receipt{value: data.length}(id(2)), last, list);
    }

    function id(uint256 seed) private pure returns (uint256) {
        return apply_(half, seed);
    }

    function half(uint256 x) private pure returns (uint256) {
        return x / 2;
    }

    function apply_(function(uint256) pure returns (uint256) f, uint256 x) private pure returns (uint256) {
        return f(x);
    }

    function close() public override(Base) {
        super.close();
    }
}
