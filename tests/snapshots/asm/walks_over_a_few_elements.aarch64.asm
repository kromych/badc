
walks_over_a_few_elements.aarch64:	file format elf64-littleaarch64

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

<leave>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	stp	x0, x1, [x3]
               	str	x2, [x3, #0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	brk	#0x1

<digits>:
               	add	x0, x0, x0, lsl #2
               	lsl	x0, x0, #1
               	add	x0, x0, x0, lsl #2
               	lsl	x0, x0, #1
               	add	x0, x0, #0x7
               	ret

<bytes>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	add	x2, sp, #0x8
               	mov	x4, #0x2                // =2
               	stp	x0, x4, [sp, #0x8]
               	mov	x3, #0x3                // =3
               	str	x3, [sp, #0x18]
               	str	x3, [sp, #0x28]
               	mov	x5, #0x1                // =1
               	str	x5, [sp, #0x20]
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x666, lsl #16
               	mul	x5, x1, x17
               	lsr	x5, x5, #32
               	mov	x6, #0x28               // =40
               	msub	x5, x5, x6, x1
               	ldrb	w5, [x2, x5]
               	add	x5, x5, x0
               	add	x0, x1, #0x8
               	str	x4, [sp, #0x20]
               	mov	x4, #0x7                // =7
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x666, lsl #16
               	mul	x6, x0, x17
               	lsr	x6, x6, #32
               	mov	x7, #0x28               // =40
               	msub	x0, x6, x7, x0
               	ldrb	w0, [x2, x0]
               	madd	x0, x5, x4, x0
               	add	x4, x0, #0x2
               	add	x0, x1, #0x10
               	str	x3, [sp, #0x20]
               	mov	x1, #0x7                // =7
               	mov	x17, #0x6667            // =26215
               	movk	x17, #0x666, lsl #16
               	mul	x3, x0, x17
               	lsr	x3, x3, #32
               	mov	x5, #0x28               // =40
               	msub	x0, x3, x5, x0
               	ldrb	w0, [x2, x0]
               	madd	x0, x4, x1, x0
               	add	x0, x0, #0x3
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret

<nested>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x7, x0
               	mov	x5, x1
               	sub	x6, x2, #0x1
               	mov	x1, #0x0                // =0
               	mov	x2, #0x1                // =1
               	lsl	x3, x6, #2
               	add	x0, x3, #0x3
               	cmp	x0, x5
               	b.lt	<addr>
               	mov	x4, x2
               	mov	x3, #0xa                // =10
               	madd	x2, x4, x3, x2
               	bl	<addr>
               	brk	#0x1
               	ldr	x1, [x7, x0, lsl #3]
               	mov	x4, #0x2                // =2
               	cbnz	x6, <addr>
               	mov	x4, #0x3                // =3
               	add	x0, x3, #0x1
               	cmp	x0, x5
               	b.ge	<addr>
               	add	x1, x1, x1, lsl #1
               	ldr	x0, [x7, x0, lsl #3]
               	add	x0, x1, x0
               	add	x0, x0, x0, lsl #1
               	add	x0, x0, #0x4
               	add	x0, x0, x0, lsl #1
               	add	x1, x0, #0x2
               	mov	x0, #0x7                // =7
               	cmp	x5, #0x7
               	b.gt	<addr>
               	mov	x16, x4
               	mov	x4, x2
               	mov	x2, x16
               	b	<addr>
               	add	x0, x1, x1, lsl #1
               	add	x0, x0, #0x8
               	add	x0, x0, x0, lsl #1
               	add	x0, x0, #0x5
               	add	x0, x0, x0, lsl #1
               	add	x0, x0, #0x6
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	x3, x5
               	b.lt	<addr>
               	mov	x0, x3
               	b	<addr>
               	add	x0, x1, x1, lsl #1
               	ldr	x1, [x7, x3, lsl #3]
               	add	x1, x0, x1
               	b	<addr>

<written>:
               	add	x1, x0, #0x1
               	add	x2, x0, #0xca
               	add	x3, x0, x0, lsl #2
               	add	x3, x3, x1
               	add	x4, x0, #0x12e
               	add	x3, x3, x3, lsl #2
               	add	x2, x3, x2
               	add	x0, x2, x0
               	add	x0, x0, x1
               	add	x0, x0, x4
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x60]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x20]
               	ldr	x0, [sp, #0x20]
               	mov	x1, #0x7                // =7
               	bl	<addr>
               	cmp	x0, #0x6b
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	add	x21, sp, #0x28
               	stp	xzr, xzr, [x21]
               	stp	xzr, xzr, [x21, #0x10]
               	str	xzr, [x21, #0x20]
               	mov	x20, #0x0               // =0
               	lsr	x22, x20, #3
               	ldr	x0, [sp, #0x20]
               	add	x0, x0, x0, lsl #3
               	mov	x1, x20
               	bl	<addr>
               	str	x0, [x21, x22, lsl #3]
               	add	x20, x20, #0x8
               	cmp	w20, #0x28
               	b.lo	<addr>
               	ldr	x0, [sp, #0x28]
               	cmp	x0, #0x394
               	b.ne	<addr>
               	ldr	x0, [sp, #0x30]
               	cmp	x0, #0x244
               	b.ne	<addr>
               	ldr	x0, [sp, #0x38]
               	cmp	x0, #0x26e
               	b.ne	<addr>
               	ldr	x0, [sp, #0x40]
               	cmp	x0, #0x219
               	b.ne	<addr>
               	ldr	x0, [sp, #0x48]
               	cmp	x0, #0x29e
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0xa                // =10
               	mov	x2, #0x4                // =4
               	mov	x3, #0x4                // =4
               	bl	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	cmp	x1, #0xf
               	b.ne	<addr>
               	ldr	x1, [x0, #0x8]
               	cbnz	x1, <addr>
               	ldr	x0, [x0, #0x10]
               	cmp	x0, #0xb
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	mov	x1, #0x5                // =5
               	mov	x2, #0x1                // =1
               	mov	x3, #0x4                // =4
               	bl	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	cmp	x1, #0x7
               	b.ne	<addr>
               	ldr	x1, [x0, #0x8]
               	cmp	x1, #0x8c
               	b.ne	<addr>
               	ldr	x0, [x0, #0x10]
               	cmp	x0, #0xd
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	ldr	x0, [sp, #0x20]
               	mov	x1, #0x2                // =2
               	bl	<addr>
               	cmp	x0, #0x220
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret
