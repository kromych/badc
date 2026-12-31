
setjmp_longjmp_roundtrip.aarch64:	file format elf64-littleaarch64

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

<deep>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x158]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x158]
               	cmp	w0, #0x0
               	b.le	<addr>
               	sub	x0, x0, #0x1
               	ldrsw	x2, [x1, #0x158]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x158]
               	cmp	w0, #0x0
               	b.le	<addr>
               	sub	x0, x0, #0x1
               	ldrsw	x2, [x1, #0x158]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x158]
               	cmp	w0, #0x0
               	b.le	<addr>
               	sub	x0, x0, #0x1
               	ldrsw	x2, [x1, #0x158]
               	add	x2, x2, #0x1
               	str	w2, [x1, #0x158]
               	cmp	w0, #0x0
               	b.le	<addr>
               	sub	x0, x0, #0x1
               	mov	x1, #0x2a               // =42
               	ldp	x29, x30, [sp], #0x10
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x2a               // =42
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x2a               // =42
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x2a               // =42
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x2a               // =42
               	bl	<addr>
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <page>
               	mov	x1, #0x1                // =1
               	str	w1, [x0, #0x160]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	str	wzr, [x0, #0x158]
               	mov	x0, #0x5                // =5
               	mov	x1, #0x2a               // =42
               	bl	<addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x158]
               	cmp	w0, #0x6
               	b.eq	<addr>
               	mov	x0, #0xc                // =12
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	mov	x1, #0x2                // =2
               	str	w1, [x0, #0x160]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	str	wzr, [x0, #0x15c]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x15c]
               	cmp	w1, #0x1
               	b.eq	<addr>
               	mov	x0, #0x16               // =22
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	mov	x2, #0x3                // =3
               	str	w2, [x1, #0x160]
               	str	wzr, [x0, #0x15c]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x15c]
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x20               // =32
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	mov	x1, #0x1                // =1
               	str	w1, [x0, #0x15c]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	brk	#0x1
               	adrp	x0, <page>
               	mov	x1, #0x7                // =7
               	str	w1, [x0, #0x15c]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	brk	#0x1
