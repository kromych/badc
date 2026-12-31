
binop_spill_lhs_rhs_in_dst.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<sum_at_high>:
               	sxtw	x1, w1
               	ldrsw	x5, [x0, w2, sxtw #2]
               	mov	x3, #0x0                // =0
               	cmp	w1, w2
               	b.gt	<addr>
               	ldrsw	x4, [x0, x1, lsl #2]
               	add	x3, x3, x4
               	add	x1, x1, #0x1
               	cmp	w1, w2
               	b.le	<addr>
               	add	x0, x3, x5
               	ret

<main>:
               	mov	x0, #0x3b               // =59
               	ret
