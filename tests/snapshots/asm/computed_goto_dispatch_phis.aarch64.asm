
computed_goto_dispatch_phis.aarch64:	file format elf64-littleaarch64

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

<run>:
               	mov	x5, #0x0                // =0
               	mov	x3, #0x1                // =1
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	ldr	x2, [x4]
               	add	x2, x2, #0x1
               	str	x2, [x4]
               	adrp	x7, <page>
               	add	x7, x7, <lo12>
               	ldr	x6, [x7]
               	mov	x2, x3
               	br	x6
               	add	x1, x1, #0x8
               	add	x6, x2, #0x1
               	ldr	x2, [x0, x2, lsl #3]
               	stur	x2, [x1, #-0x8]
               	add	x2, x6, #0x1
               	ldr	x6, [x0, x6, lsl #3]
               	ldr	x8, [x4, x6, lsl #3]
               	add	x8, x8, #0x1
               	str	x8, [x4, x6, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x6, lsl #3]
               	br	x6
               	sub	x1, x1, #0x8
               	ldur	x6, [x1, #-0x8]
               	ldr	x8, [x1]
               	add	x6, x6, x8
               	stur	x6, [x1, #-0x8]
               	add	x8, x2, #0x1
               	ldr	x2, [x0, x2, lsl #3]
               	ldr	x6, [x4, x2, lsl #3]
               	add	x6, x6, #0x1
               	str	x6, [x4, x2, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x2, lsl #3]
               	mov	x2, x8
               	br	x6
               	sub	x1, x1, #0x8
               	ldur	x6, [x1, #-0x8]
               	ldr	x8, [x1]
               	sub	x6, x6, x8
               	stur	x6, [x1, #-0x8]
               	add	x8, x2, #0x1
               	ldr	x2, [x0, x2, lsl #3]
               	ldr	x6, [x4, x2, lsl #3]
               	add	x6, x6, #0x1
               	str	x6, [x4, x2, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x2, lsl #3]
               	mov	x2, x8
               	br	x6
               	sub	x1, x1, #0x8
               	ldur	x6, [x1, #-0x8]
               	ldr	x8, [x1]
               	mul	x6, x6, x8
               	stur	x6, [x1, #-0x8]
               	add	x8, x2, #0x1
               	ldr	x2, [x0, x2, lsl #3]
               	ldr	x6, [x4, x2, lsl #3]
               	add	x6, x6, #0x1
               	str	x6, [x4, x2, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x2, lsl #3]
               	mov	x2, x8
               	br	x6
               	ldur	x6, [x1, #-0x8]
               	str	x6, [x1]
               	add	x1, x1, #0x8
               	add	x8, x2, #0x1
               	ldr	x2, [x0, x2, lsl #3]
               	ldr	x6, [x4, x2, lsl #3]
               	add	x6, x6, #0x1
               	str	x6, [x4, x2, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x2, lsl #3]
               	mov	x2, x8
               	br	x6
               	ldur	x6, [x1, #-0x8]
               	ldur	x8, [x1, #-0x10]
               	stur	x8, [x1, #-0x8]
               	stur	x6, [x1, #-0x10]
               	add	x8, x2, #0x1
               	ldr	x2, [x0, x2, lsl #3]
               	ldr	x6, [x4, x2, lsl #3]
               	add	x6, x6, #0x1
               	str	x6, [x4, x2, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x2, lsl #3]
               	mov	x2, x8
               	br	x6
               	add	x6, x2, #0x1
               	ldr	x2, [x0, x2, lsl #3]
               	ldur	x8, [x1, #-0x8]
               	cmp	x8, #0x0
               	csel	x6, x2, x6, ne
               	add	x2, x6, #0x1
               	ldr	x6, [x0, x6, lsl #3]
               	ldr	x8, [x4, x6, lsl #3]
               	add	x8, x8, #0x1
               	str	x8, [x4, x6, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x6, lsl #3]
               	br	x6
               	ldur	x6, [x1, #-0x8]
               	sub	x6, x6, #0x1
               	stur	x6, [x1, #-0x8]
               	add	x8, x2, #0x1
               	ldr	x2, [x0, x2, lsl #3]
               	ldr	x6, [x4, x2, lsl #3]
               	add	x6, x6, #0x1
               	str	x6, [x4, x2, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x2, lsl #3]
               	mov	x2, x8
               	br	x6
               	add	x5, x5, #0x2
               	add	x5, x5, #0x1
               	add	x8, x2, #0x1
               	ldr	x2, [x0, x2, lsl #3]
               	ldr	x6, [x4, x2, lsl #3]
               	add	x6, x6, #0x1
               	str	x6, [x4, x2, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x2, lsl #3]
               	mov	x2, x8
               	br	x6
               	ldr	x6, [x0, x2, lsl #3]
               	add	x5, x5, x6
               	add	x6, x2, #0x1
               	ldr	x6, [x0, x6, lsl #3]
               	add	x5, x5, x6, lsl #1
               	add	x6, x2, #0x2
               	ldr	x6, [x0, x6, lsl #3]
               	add	x6, x6, x6, lsl #1
               	add	x5, x5, x6
               	add	x6, x2, #0x3
               	ldr	x6, [x0, x6, lsl #3]
               	add	x5, x5, x6, lsl #2
               	add	x6, x2, #0x4
               	add	x2, x6, #0x1
               	ldr	x6, [x0, x6, lsl #3]
               	ldr	x8, [x4, x6, lsl #3]
               	add	x8, x8, #0x1
               	str	x8, [x4, x6, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x6, lsl #3]
               	br	x6
               	add	x8, x2, #0x1
               	ldr	x2, [x0, x2, lsl #3]
               	ldr	x6, [x4, x2, lsl #3]
               	add	x6, x6, #0x1
               	str	x6, [x4, x2, lsl #3]
               	add	x3, x3, #0x1
               	ldr	x6, [x7, x2, lsl #3]
               	mov	x2, x8
               	br	x6
               	b	<addr>
               	ldur	x0, [x1, #-0x8]
               	mov	x17, #0x3e8             // =1000
               	mul	x0, x0, x17
               	mov	x17, #0xa               // =10
               	mul	x1, x5, x17
               	add	x0, x0, x1
               	add	x0, x0, x3
               	ret

<run_switch>:
               	mov	x5, #0x0                // =0
               	mov	x2, x5
               	mov	x4, x5
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.hs	<addr>
               	adrp	x17, <page>
               	add	x17, x17, <lo12>
               	ldr	x17, [x17, x4, lsl #3]
               	br	x17
               	add	x1, x1, #0x8
               	add	x4, x3, #0x1
               	ldr	x3, [x0, x3, lsl #3]
               	stur	x3, [x1, #-0x8]
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	sub	x1, x1, #0x8
               	ldur	x4, [x1, #-0x8]
               	ldr	x6, [x1]
               	add	x4, x4, x6
               	stur	x4, [x1, #-0x8]
               	mov	x4, x3
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	sub	x1, x1, #0x8
               	ldur	x4, [x1, #-0x8]
               	ldr	x6, [x1]
               	sub	x4, x4, x6
               	stur	x4, [x1, #-0x8]
               	mov	x4, x3
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	sub	x1, x1, #0x8
               	ldur	x4, [x1, #-0x8]
               	ldr	x6, [x1]
               	mul	x4, x4, x6
               	stur	x4, [x1, #-0x8]
               	mov	x4, x3
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	ldur	x4, [x1, #-0x8]
               	str	x4, [x1]
               	add	x1, x1, #0x8
               	mov	x4, x3
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	ldur	x4, [x1, #-0x8]
               	ldur	x6, [x1, #-0x10]
               	stur	x6, [x1, #-0x8]
               	stur	x4, [x1, #-0x10]
               	mov	x4, x3
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	add	x4, x3, #0x1
               	ldr	x3, [x0, x3, lsl #3]
               	ldur	x6, [x1, #-0x8]
               	cmp	x6, #0x0
               	csel	x4, x3, x4, ne
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	ldur	x4, [x1, #-0x8]
               	sub	x4, x4, #0x1
               	stur	x4, [x1, #-0x8]
               	mov	x4, x3
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	add	x2, x2, #0x3
               	mov	x4, x3
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	add	x2, x2, #0x1
               	mov	x4, x3
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	ldr	x4, [x0, x3, lsl #3]
               	add	x2, x2, x4
               	add	x4, x3, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x2, x2, x4, lsl #1
               	add	x4, x3, #0x2
               	ldr	x4, [x0, x4, lsl #3]
               	add	x4, x4, x4, lsl #1
               	add	x2, x2, x4
               	add	x4, x3, #0x3
               	ldr	x4, [x0, x4, lsl #3]
               	add	x2, x2, x4, lsl #2
               	add	x4, x3, #0x4
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	b	<addr>
               	mov	x4, x3
               	add	x3, x4, #0x1
               	ldr	x4, [x0, x4, lsl #3]
               	add	x5, x5, #0x1
               	cmp	x4, #0xd
               	b.lo	<addr>
               	ldur	x0, [x1, #-0x8]
               	mov	x17, #0x3e8             // =1000
               	mul	x0, x0, x17
               	mov	x17, #0xa               // =10
               	mul	x1, x2, x17
               	add	x0, x0, x1
               	add	x0, x0, x5
               	ret

<records>:
               	mov	x2, #0x0                // =0
               	adrp	x8, <page>
               	add	x8, x8, <lo12>
               	add	x0, x0, #0x1
               	ldr	x6, [x8]
               	mov	x5, x2
               	mov	x3, x2
               	mov	x4, x2
               	br	x6
               	add	x4, x4, #0x1
               	ldrb	w6, [x0]
               	cbnz	w6, <addr>
               	add	x0, x0, #0x1
               	add	x3, x3, #0x64
               	ldrb	w6, [x0], #0x1
               	add	x6, x1, x6, lsl #4
               	ldr	x9, [x6]
               	ldr	x6, [x6, #0x8]
               	cmp	x6, x5
               	csel	x2, x9, x2, gt
               	csel	x5, x6, x5, gt
               	add	x3, x3, #0x1
               	ldrb	w6, [x0], #0x1
               	ldr	x6, [x8, x6, lsl #3]
               	br	x6
               	add	x0, x0, #0x1
               	ldr	x6, [x8, x6, lsl #3]
               	br	x6
               	b	<addr>
               	mov	x17, #0x2710            // =10000
               	mul	x0, x2, x17
               	mov	x17, #0x3e8             // =1000
               	mul	x1, x5, x17
               	add	x0, x0, x1
               	mov	x17, #0xa               // =10
               	mul	x1, x3, x17
               	add	x0, x0, x1
               	add	x0, x0, x4
               	ret

<depth>:
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x0                // =0
               	ldrb	w3, [x0]
               	ldr	x3, [x2, x3, lsl #3]
               	br	x3
               	ldrb	w3, [x0, #0x1]
               	add	x0, x0, #0x2
               	add	x1, x1, x3
               	b	<addr>
               	mov	x0, x1
               	ret

<main>:
               	str	x20, [sp, #-0xa0]!
               	stp	x29, x30, [sp, #0x90]
               	add	x29, sp, #0x90
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	sub	x1, x29, #0x80
               	bl	<addr>
               	mov	x20, x0
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	sub	x1, x29, #0x80
               	bl	<addr>
               	cmp	x20, x0
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x20, [sp], #0xa0
               	ret
               	mov	x17, #0xbadb            // =47835
               	movk	x17, #0x1, lsl #16
               	cmp	x20, x17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x20, [sp], #0xa0
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	x1, [x0]
               	ldr	x2, [x0, #0x8]
               	add	x1, x1, x2
               	ldr	x2, [x0, #0x10]
               	add	x1, x1, x2
               	ldr	x2, [x0, #0x18]
               	add	x1, x1, x2
               	ldr	x2, [x0, #0x20]
               	add	x1, x1, x2
               	ldr	x2, [x0, #0x28]
               	add	x1, x1, x2
               	ldr	x2, [x0, #0x30]
               	add	x1, x1, x2
               	ldr	x2, [x0, #0x38]
               	add	x1, x1, x2
               	ldr	x2, [x0, #0x40]
               	add	x1, x1, x2
               	ldr	x2, [x0, #0x48]
               	add	x2, x1, x2
               	ldr	x1, [x0, #0x50]
               	add	x2, x2, x1
               	ldr	x3, [x0, #0x58]
               	add	x2, x2, x3
               	ldr	x3, [x0, #0x60]
               	add	x3, x2, x3
               	ldr	x2, [x0, #0x68]
               	add	x3, x3, x2
               	cmp	x3, #0x1f
               	b.ne	<addr>
               	ldr	x0, [x0, #0x30]
               	cmp	x0, #0x3
               	b.ne	<addr>
               	cmp	x1, #0x1
               	b.ne	<addr>
               	cmp	x2, #0x1
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x20, [sp], #0xa0
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	bl	<addr>
               	mov	x17, #0x5403            // =21507
               	movk	x17, #0x1, lsl #16
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x20, [sp], #0xa0
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	x0, #0xf
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x20, [sp], #0xa0
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x90]
               	ldr	x20, [sp], #0xa0
               	ret
