
a_select_on_the_low_word_of_a_wide_mask.aarch64:	file format elf64-littleaarch64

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

<sign_word>:
               	sxtw	x1, w1
               	sxtw	x2, w2
               	and	x0, x0, #0xffffffff80000000
               	cmp	w0, #0x0
               	csel	x0, x1, x2, ne
               	ret

<two_bits>:
               	sxtw	x1, w1
               	sxtw	x2, w2
               	and	x0, x0, #0x8000000080000000
               	cmp	w0, #0x0
               	csel	x0, x1, x2, ne
               	ret

<low_bit>:
               	sxtw	x1, w1
               	sxtw	x2, w2
               	tst	x0, #0x1
               	csel	x0, x1, x2, ne
               	ret

<low_mask>:
               	sxtw	x1, w1
               	sxtw	x2, w2
               	tst	x0, #0xffff8000
               	csel	x0, x1, x2, ne
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x20, #0x0               // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x0, x0, x20, lsl #3
               	ldr	x21, [x0]
               	mov	x0, x21
               	mov	x1, #0x1                // =1
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldrsw	x1, [x1, x20, lsl #2]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, x21
               	mov	x1, #0x1                // =1
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldrsw	x1, [x1, x20, lsl #2]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, x21
               	mov	x1, #0x1                // =1
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldrsw	x1, [x1, x20, lsl #2]
               	cmp	w0, w1
               	b.ne	<addr>
               	mov	x0, x21
               	mov	x1, #0x1                // =1
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	ldrsw	x1, [x1, x20, lsl #2]
               	cmp	w0, w1
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x6
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	add	x0, x20, #0x1f
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	add	x0, x20, #0x15
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	add	x0, x20, #0xb
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	add	x0, x20, #0x1
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
