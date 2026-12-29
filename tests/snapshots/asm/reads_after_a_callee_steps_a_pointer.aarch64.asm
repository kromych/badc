
reads_after_a_callee_steps_a_pointer.aarch64:	file format elf64-littleaarch64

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

<clear>:
               	mov	x2, #0x0                // =0
               	sub	x3, x1, #0x10
               	mov	x17, #0xffef            // =65519
               	movk	x17, #0x7fff, lsl #16
               	cmp	x3, x17
               	b.hi	<addr>
               	and	x2, x1, #0xfffffffffffffff8
               	lsl	x4, x2, #1
               	mov	x3, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	str	q0, [x0, x3]
               	add	x3, x3, #0x10
               	cmp	x3, x4
               	b.ne	<addr>
               	and	x1, x1, #0x7
               	add	x3, x0, x2, lsl #1
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	strh	wzr, [x3]
               	add	x2, x2, #0x1
               	add	x3, x0, x2, lsl #1
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	ret

<clear_down>:
               	cmp	x0, x1
               	b.eq	<addr>
               	sub	x0, x0, #0x2
               	strh	wzr, [x0]
               	cmp	x0, x1
               	b.ne	<addr>
               	ret

<through>:
               	add	x0, x0, #0x2
               	b	<addr>

<count>:
               	sxtw	x1, w1
               	add	x1, x0, x1, lsl #4
               	cmp	x0, x1
               	b.hs	<addr>
               	ldr	x3, [x0, #0x8]
               	add	x3, x3, x2
               	str	x3, [x0, #0x8]
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.lo	<addr>
               	ret

<behind>:
               	cbz	x1, <addr>
               	stp	x20, x21, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	mov	x20, x1
               	add	x21, x0, #0x10
               	sub	x1, x20, #0x1
               	mov	x0, x21
               	bl	<addr>
               	stur	x20, [x21, #-0x10]
               	ldp	x29, x30, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x20
               	ret
               	ret

<one_of_two>:
               	add	x2, x0, #0x2
               	cmp	w1, #0x0
               	csel	x0, x2, x0, ne
               	strh	wzr, [x0]
               	ret

<in_turns>:
               	add	x2, x0, #0x2
               	subs	x1, x1, #0x1
               	b.lo	<addr>
               	strh	wzr, [x0]
               	add	x0, x0, #0x4
               	mov	x16, x0
               	mov	x0, x2
               	mov	x2, x16
               	subs	x1, x1, #0x1
               	b.hs	<addr>
               	ret

<up>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0x8000             // =32768
               	movk	x1, #0x8001, lsl #16
               	str	w1, [sp]
               	mov	x1, #0x8002             // =32770
               	movk	x1, #0x8003, lsl #16
               	str	w1, [sp, #0x4]
               	mov	x1, #0x8004             // =32772
               	movk	x1, #0x8005, lsl #16
               	str	w1, [sp, #0x8]
               	add	x0, x0, #0x2
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	bl	<addr>
               	ldrh	w0, [sp, #0x2]
               	cbz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w0, [sp, #0x4]
               	cbz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w0, [sp, #0x6]
               	cbz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w0, [sp]
               	cmp	w0, #0x8, lsl #12       // =0x8000
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x8]
               	mov	x17, #0x8004            // =32772
               	cmp	w0, w17
               	b.ne	<addr>
               	ldrh	w0, [sp, #0xa]
               	mov	x17, #0x8005            // =32773
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x4                // =4
               	b	<addr>

<down>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, sp
               	mov	x1, #0x8000             // =32768
               	movk	x1, #0x8001, lsl #16
               	str	w1, [sp]
               	mov	x1, #0x8002             // =32770
               	movk	x1, #0x8003, lsl #16
               	str	w1, [sp, #0x4]
               	mov	x1, #0x8004             // =32772
               	movk	x1, #0x8005, lsl #16
               	str	w1, [sp, #0x8]
               	add	x0, x0, #0xa
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	sub	x1, x0, x1, lsl #1
               	bl	<addr>
               	ldrh	w0, [sp, #0x8]
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w0, [sp, #0x6]
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w0, [sp, #0x4]
               	cbz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w0, [sp]
               	cmp	w0, #0x8, lsl #12       // =0x8000
               	b.ne	<addr>
               	ldrh	w0, [sp, #0x2]
               	mov	x17, #0x8001            // =32769
               	cmp	w0, w17
               	b.ne	<addr>
               	ldrh	w0, [sp, #0xa]
               	mov	x17, #0x8005            // =32773
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	b	<addr>

<chosen>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	add	x0, sp, #0x8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x0, x0, #0x2
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	bl	<addr>
               	ldrh	w0, [sp, #0xc]
               	cbz	w0, <addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w0, [sp, #0xa]
               	mov	x17, #0x8001            // =32769
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	add	x0, sp, #0x8
               	bl	<addr>
               	ldrh	w0, [sp, #0x8]
               	cbz	w0, <addr>
               	mov	x0, #0x18               // =24
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w0, [sp, #0xa]
               	cbz	w0, <addr>
               	mov	x0, #0x19               // =25
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w0, [sp, #0xc]
               	cbnz	w0, <addr>
               	ldrh	w0, [sp, #0xe]
               	mov	x17, #0x8003            // =32771
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1a               // =26
               	b	<addr>

<global>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x8000             // =32768
               	movk	x1, #0x8001, lsl #16
               	str	w1, [x0]
               	mov	x1, #0x8002             // =32770
               	movk	x1, #0x8003, lsl #16
               	str	w1, [x0, #0x4]
               	mov	x1, #0x8004             // =32772
               	movk	x1, #0x8005, lsl #16
               	str	w1, [x0, #0x8]
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	bl	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0, #0x2]
               	cbz	w1, <addr>
               	mov	x0, #0x9                // =9
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w1, [x0, #0x4]
               	cbz	w1, <addr>
               	mov	x0, #0xa                // =10
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w1, [x0, #0x6]
               	cbz	w1, <addr>
               	mov	x0, #0xb                // =11
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrh	w1, [x0]
               	cmp	w1, #0x8, lsl #12       // =0x8000
               	b.ne	<addr>
               	ldrh	w0, [x0, #0x8]
               	mov	x17, #0x8004            // =32772
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xc                // =12
               	b	<addr>

<records>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldp	x16, x17, [x1, #0x30]
               	stp	x16, x17, [x0, #0x30]
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	mov	x2, #0x5                // =5
               	bl	<addr>
               	ldr	x0, [sp, #0x8]
               	cmp	x0, #0xf
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x18]
               	cmp	x0, #0x19
               	b.eq	<addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x28]
               	cmp	x0, #0x23
               	b.eq	<addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x38]
               	cmp	x0, #0x28
               	b.ne	<addr>
               	ldr	x0, [sp, #0x10]
               	cmp	x0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x0, sp
               	bl	<addr>
               	ldr	x0, [sp]
               	cmp	x0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x10]
               	cmp	x0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x20]
               	cmp	x0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x30]
               	cmp	x0, #0x4
               	mov	x17, #0x14              // =20
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret

<in_a_loop>:
               	stp	x20, x21, [sp, #-0x60]!
               	str	x22, [sp, #0x10]
               	stp	x29, x30, [sp, #0x50]
               	add	x29, sp, #0x50
               	add	x22, sp, #0x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x22]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x22, #0x10]
               	ldp	x16, x17, [x0, #0x20]
               	stp	x16, x17, [x22, #0x20]
               	mov	x21, #0x0               // =0
               	mov	x20, #0x1               // =1
               	adrp	x0, <page>
               	ldr	x1, [x0, #0x10]
               	mov	x0, x22
               	mov	x2, x20
               	bl	<addr>
               	ldr	x0, [sp, #0x48]
               	add	x21, x21, x0
               	add	x20, x20, #0x1
               	cmp	w20, #0x4
               	b.le	<addr>
               	cmp	x21, #0x14
               	mov	x17, #0x15              // =21
               	csel	x0, xzr, x17, eq
               	ldp	x29, x30, [sp, #0x50]
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x60
               	ret

<main>:
               	stp	x20, x21, [sp, #-0x50]!
               	stp	x29, x30, [sp, #0x40]
               	add	x29, sp, #0x40
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	add	x21, sp, #0x10
               	str	x0, [sp, #0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x18]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x20]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x28]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x30]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x38]
               	mov	x20, #0x0               // =0
               	add	x0, x21, x20, lsl #3
               	ldr	x0, [x0]
               	blr	x0
               	cbnz	w0, <addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x6
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp], #0x50
               	ret
               	ldp	x29, x30, [sp, #0x40]
               	ldp	x20, x21, [sp], #0x50
               	ret
