
pattern_match_posix.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x20, x21, [sp, #-0x80]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x29, x30, [sp, #0x70]
               	add	x29, sp, #0x70
               	mov	x20, #0x0               // =0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x18               // =24
               	madd	x21, x20, x1, x0
               	ldr	x0, [x21]
               	ldr	x1, [x21, #0x8]
               	ldrsw	x2, [x21, #0x10]
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	cset	x0, eq
               	ldrsw	x1, [x21, #0x14]
               	cmp	w0, w1
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x37
               	b.lt	<addr>
               	mov	x20, #0x0               // =0
               	b	<addr>
               	add	x0, sp, #0x30
               	bl	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x2f
               	b.ge	<addr>
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	mov	x17, #0x30              // =48
               	mul	x23, x20, x17
               	add	x21, x22, x23
               	ldr	x1, [x21]
               	ldrsw	x2, [x21, #0x8]
               	add	x0, sp, #0x30
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	mov	x0, #-0x100000002       // =-4294967298
               	str	x0, [sp, #0x20]
               	str	x0, [sp, #0x28]
               	ldr	x1, [x21, #0x10]
               	add	x0, x22, x23
               	ldrsw	x4, [x0, #0x18]
               	add	x0, sp, #0x30
               	mov	x2, #0x2                // =2
               	add	x3, sp, #0x20
               	bl	<addr>
               	sxtw	x0, w0
               	cmp	x0, #0x0
               	mov	x16, #0x1               // =1
               	csel	x1, x16, xzr, ne
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x2, #0x30               // =48
               	madd	x0, x20, x2, x0
               	ldrsw	x2, [x0, #0x1c]
               	cmp	w1, w2
               	b.ne	<addr>
               	cbnz	w1, <addr>
               	ldrsw	x1, [sp, #0x20]
               	ldrsw	x2, [x0, #0x20]
               	cmp	w1, w2
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x24]
               	ldrsw	x2, [x0, #0x24]
               	cmp	w1, w2
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x28]
               	ldrsw	x2, [x0, #0x28]
               	cmp	w1, w2
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x2c]
               	ldrsw	x0, [x0, #0x2c]
               	cmp	w1, w0
               	b.eq	<addr>
               	add	x0, sp, #0x30
               	bl	<addr>
               	add	x0, x20, #0x38
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	add	x0, sp, #0x30
               	bl	<addr>
               	add	x0, x20, #0x38
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	add	x0, x20, #0x38
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
               	add	x0, x20, #0x1
               	ldp	x29, x30, [sp, #0x70]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x80
               	ret
