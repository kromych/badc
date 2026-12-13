
long_double_abi_storage.aarch64:	file format elf64-littleaarch64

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
               	stp	x20, x21, [sp, #-0x50]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	mov	x20, #0x0               // =0
               	add	x22, sp, #0x20
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	ldr	x21, [x0, x20, lsl #3]
               	fmov	d0, x21
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	ldr	q0, [x22]
               	bl	<addr>
               	fmov	x0, d0
               	cmp	x0, x21
               	b.ne	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0xc
               	b.lo	<addr>
               	mov	x16, #0x7ff8000000000000 // =9221120237041090560
               	fmov	d0, x16
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	add	x7, sp, #0x20
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	x0, d0
               	and	x1, x0, #0x7ff0000000000000
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x1, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	and	x0, x0, #0xfffffffffffff
               	cbnz	x0, <addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x17, #0x8340            // =33600
               	add	x20, x0, x17
               	fmov	d0, #3.00000000
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x17, #0x8348            // =33608
               	add	x1, x0, x17
               	ldr	x2, [sp, #0x38]
               	str	x2, [x1]
               	mov	x17, #0x8340            // =33600
               	add	x7, x0, x17
               	ldr	q0, [x7]
               	bl	<addr>
               	fmov	d1, #3.00000000
               	fcmp	d0, d1
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	mov	x0, #0x3fff000000000000 // =4611404543450677248
               	stp	xzr, x0, [sp, #0x20]
               	ldrb	w2, [sp, #0x28]
               	ldrb	w3, [sp, #0x29]
               	ldrb	w4, [sp, #0x2a]
               	ldrb	w5, [sp, #0x2b]
               	ldrb	w6, [sp, #0x2c]
               	ldrb	w7, [sp, #0x2d]
               	ldrb	w1, [sp, #0x2e]
               	ldrb	w0, [sp, #0x2f]
               	cmp	w0, #0x3f
               	b.ne	<addr>
               	cmp	w1, #0xff
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	cbz	w2, <addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	cbnz	w3, <addr>
               	cbnz	w4, <addr>
               	cbnz	w5, <addr>
               	cbnz	w6, <addr>
               	cbnz	w7, <addr>
               	mov	x16, #0x1               // =1
               	fmov	d0, x16
               	bl	<addr>
               	str	q0, [sp, #0x30]
               	ldr	x0, [sp, #0x30]
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x38]
               	str	x0, [sp, #0x28]
               	ldrb	w0, [sp, #0x20]
               	ldrb	w1, [sp, #0x21]
               	ldrb	w2, [sp, #0x22]
               	ldrb	w3, [sp, #0x23]
               	ldrb	w4, [sp, #0x24]
               	ldrb	w5, [sp, #0x25]
               	ldrb	w6, [sp, #0x26]
               	ldrb	w7, [sp, #0x27]
               	ldrb	w8, [sp, #0x28]
               	ldrb	w9, [sp, #0x29]
               	ldrb	w10, [sp, #0x2a]
               	ldrb	w11, [sp, #0x2b]
               	ldrb	w12, [sp, #0x2c]
               	ldrb	w13, [sp, #0x2d]
               	ldrb	w14, [sp, #0x2e]
               	ldrb	w15, [sp, #0x2f]
               	cmp	w15, #0x3b
               	b.ne	<addr>
               	cmp	w14, #0xcd
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	cbz	w0, <addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	cbnz	w1, <addr>
               	cbnz	w2, <addr>
               	cbnz	w3, <addr>
               	cbnz	w4, <addr>
               	cbnz	w5, <addr>
               	cbnz	w6, <addr>
               	cbnz	w7, <addr>
               	cbnz	w8, <addr>
               	cbnz	w9, <addr>
               	cbnz	w10, <addr>
               	cbnz	w11, <addr>
               	cbnz	w12, <addr>
               	cbnz	w13, <addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	add	x0, x20, #0xa
               	ldp	x29, x30, [sp, #0x40]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x50
               	ret
