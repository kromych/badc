
nans_across_joins.aarch64:	file format elf64-littleaarch64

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

<last_word>:
               	ldr	d1, [x0]
               	mov	x3, #0x1                // =1
               	b	<addr>
               	add	x3, x3, #0x1
               	fmov	x5, d1
               	cmp	w3, w1
               	b.ge	<addr>
               	ldrsw	x4, [x2]
               	fcmp	d1, d0
               	cset	x5, eq
               	add	x4, x4, x5
               	str	w4, [x2]
               	tbz	w3, #0x0, <addr>
               	ldr	d1, [x0, x3, lsl #3]
               	b	<addr>
               	scvtf	d1, x3
               	fadd	d1, d0, d1
               	b	<addr>
               	mov	x0, x5
               	ret

<exchange>:
               	ldp	d3, d5, [x0]
               	ldp	d2, d4, [x1]
               	movi	d0, #0000000000000000
               	fmov	d1, #1.00000000
               	fcmp	d2, d1
               	b.ne	<addr>
               	fadd	d0, d0, d4
               	fcmp	d3, d1
               	b.ne	<addr>
               	fadd	d0, d0, d5
               	fcmp	d2, d1
               	b.ne	<addr>
               	fadd	d0, d0, d4
               	fcmp	d3, d1
               	b.ne	<addr>
               	fadd	d0, d0, d5
               	fcmp	d2, d1
               	b.ne	<addr>
               	fadd	d0, d0, d4
               	stp	d2, d4, [x0]
               	stp	d3, d5, [x1]
               	ret
               	movi	d0, #0000000000000000
               	b	<addr>

<main>:
               	stp	x20, x21, [sp, #-0xc0]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0xb0]
               	add	x29, sp, #0xb0
               	mov	x20, #0x0               // =0
               	adrp	x22, <addr>
               	add	x22, x22, <lo12>
               	add	x0, sp, #0x58
               	add	x27, x0, #0x8
               	add	x0, sp, #0x90
               	add	x28, x0, #0x10
               	mov	x21, x20
               	b	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x8
               	b.ge	<addr>
               	mov	x23, #0x3ff0000000000000 // =4607182418800017408
               	add	x0, x20, #0x3
               	and	x0, x0, #0x7
               	ldr	x24, [x22, x0, lsl #3]
               	str	x23, [sp, #0x58]
               	ldr	x0, [x22, x20, lsl #3]
               	stp	x0, x24, [sp, #0x60]
               	str	wzr, [sp, #0x50]
               	fmov	d0, x23
               	add	x0, sp, #0x58
               	mov	x1, #0x2                // =2
               	add	x2, sp, #0x50
               	bl	<addr>
               	mov	x25, x0
               	fmov	d0, #1.00000000
               	mov	x0, x27
               	mov	x1, #0x1                // =1
               	add	x2, sp, #0x50
               	bl	<addr>
               	mov	x26, x0
               	fmov	d0, #1.00000000
               	add	x0, sp, #0x58
               	mov	x1, #0x3                // =3
               	add	x2, sp, #0x50
               	bl	<addr>
               	ldr	x1, [x22, x20, lsl #3]
               	cmp	x25, x1
               	b.ne	<addr>
               	cmp	x26, x1
               	b.ne	<addr>
               	fmov	d0, x0
               	fmov	d1, #3.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldrsw	x1, [sp, #0x50]
               	cmp	w1, #0x2
               	b.eq	<addr>
               	mov	x21, #0x1               // =1
               	fmov	d0, x0
               	ldrsw	x4, [sp, #0x50]
               	mov	x1, x20
               	mov	x3, x26
               	mov	x2, x25
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	add	x1, sp, #0x70
               	mov	x25, #0x4008000000000000 // =4613937818241073152
               	stp	x23, x25, [sp, #0x70]
               	ldr	x0, [x22, x20, lsl #3]
               	stp	x0, x24, [sp, #0x80]
               	add	x0, sp, #0x90
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	mov	x1, x28
               	mov	x2, #0x5                // =5
               	bl	<addr>
               	ldp	x2, x3, [sp, #0x90]
               	ldp	x4, x5, [sp, #0xa0]
               	fmov	d1, #6.00000000
               	fcmp	d0, d1
               	b.ne	<addr>
               	ldr	x0, [x22, x20, lsl #3]
               	cmp	x2, x0
               	b.ne	<addr>
               	cmp	x3, x24
               	b.ne	<addr>
               	cmp	x4, x23
               	b.ne	<addr>
               	cmp	x5, x25
               	b.eq	<addr>
               	mov	x21, #0x1               // =1
               	mov	x1, x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	b	<addr>
               	mov	x0, x21
               	ldp	x29, x30, [sp, #0xb0]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0xc0
               	ret
