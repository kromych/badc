
pragma_pack_bitfield_layout.aarch64:	file format elf64-littleaarch64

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

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x90
               	str	xzr, [sp]
               	ldr	w0, [sp]
               	and	x0, x0, #0xffffffffc0000000
               	orr	x0, x0, #0x3fffffff
               	str	w0, [sp]
               	ldr	x0, [sp]
               	and	x0, x0, #0xf00000003fffffff
               	mov	x17, #0x80000000        // =2147483648
               	movk	x17, #0xaaaa, lsl #32
               	movk	x17, #0xaaa, lsl #48
               	orr	x0, x0, x17
               	str	x0, [sp]
               	mov	x0, sp
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x8                // =8
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldr	w0, [sp]
               	sbfx	x0, x0, #0, #30
               	cmn	w0, #0x1
               	b.ne	<addr>
               	ldr	x0, [sp]
               	sbfx	x0, x0, #30, #30
               	mov	x17, #-0x5556           // =-21846
               	movk	x17, #0xeaaa, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	str	w0, [sp, #0x8]
               	ldurh	w0, [sp, #0x9]
               	and	x0, x0, #0xffffffffffff8000
               	orr	x0, x0, #0x7ffe
               	sturh	w0, [sp, #0x9]
               	mov	x0, #0x1234             // =4660
               	sturh	w0, [sp, #0xb]
               	add	x0, sp, #0x8
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x5                // =5
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldurh	w0, [sp, #0x9]
               	sbfx	x0, x0, #0, #15
               	cmn	w0, #0x2
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	strh	wzr, [sp, #0x28]
               	str	x0, [sp, #0x20]
               	ldur	x0, [sp, #0x21]
               	and	x0, x0, #0xf000000000000000
               	orr	x0, x0, #0xffffffffffffff
               	stur	x0, [sp, #0x21]
               	mov	x0, #0x2                // =2
               	strb	w0, [sp, #0x29]
               	add	x0, sp, #0x20
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldur	x0, [sp, #0x21]
               	sbfx	x0, x0, #0, #60
               	mov	x17, #0xffffffffffffff  // =72057594037927935
               	cmp	x0, x17
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xf                // =15
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldr	w1, [x0]
               	and	x1, x1, #0x3fffff
               	cmp	w1, #0x79a
               	b.ne	<addr>
               	ldur	w1, [x0, #0x2]
               	sbfx	x1, x1, #6, #23
               	cmn	w1, #0x771
               	b.ne	<addr>
               	ldur	w1, [x0, #0x5]
               	ubfx	x1, x1, #5, #26
               	mov	x17, #0x13de            // =5086
               	cmp	w1, w17
               	b.ne	<addr>
               	ldrh	w1, [x0, #0x8]
               	sbfx	x1, x1, #7, #5
               	cmp	w1, #0x4
               	b.ne	<addr>
               	ldur	w1, [x0, #0x9]
               	sbfx	x1, x1, #4, #20
               	cmp	w1, #0x16a
               	b.ne	<addr>
               	ldur	w0, [x0, #0xb]
               	ubfx	x0, x0, #8, #20
               	cmp	w0, #0x141
               	b.eq	<addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	str	xzr, [sp, #0x30]
               	str	wzr, [sp, #0x38]
               	strh	wzr, [sp, #0x3c]
               	strb	wzr, [sp, #0x3e]
               	ldr	w0, [sp, #0x30]
               	and	x0, x0, #0xffffffffffc00000
               	mov	x17, #0x79a             // =1946
               	orr	x0, x0, x17
               	str	w0, [sp, #0x30]
               	ldur	w0, [sp, #0x32]
               	and	x0, x0, #0xffffffffe000003f
               	mov	x17, #0x23c0            // =9152
               	movk	x17, #0x1ffe, lsl #16
               	orr	x0, x0, x17
               	stur	w0, [sp, #0x32]
               	ldur	w0, [sp, #0x35]
               	and	x0, x0, #0xffffffff8000001f
               	mov	x17, #0x7bc0            // =31680
               	movk	x17, #0x2, lsl #16
               	orr	x0, x0, x17
               	stur	w0, [sp, #0x35]
               	ldrh	w0, [sp, #0x38]
               	and	x0, x0, #0xfffffffffffff07f
               	orr	x0, x0, #0x200
               	strh	w0, [sp, #0x38]
               	ldur	w0, [sp, #0x39]
               	and	x0, x0, #0xffffffffff00000f
               	mov	x17, #0x16a0            // =5792
               	orr	x0, x0, x17
               	stur	w0, [sp, #0x39]
               	ldur	w0, [sp, #0x3b]
               	and	x0, x0, #0xfffffffff00000ff
               	mov	x17, #0x4100            // =16640
               	movk	x17, #0x1, lsl #16
               	orr	x0, x0, x17
               	stur	w0, [sp, #0x3b]
               	add	x0, sp, #0x30
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xf                // =15
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	strh	wzr, [sp, #0x48]
               	str	x0, [sp, #0x40]
               	ldur	w0, [sp, #0x41]
               	and	x0, x0, #0xffffffffc0000000
               	orr	x0, x0, #0x3fffffff
               	stur	w0, [sp, #0x41]
               	ldur	x0, [sp, #0x42]
               	and	x0, x0, #0xfff00000003fffff
               	mov	x17, #0xaa800000        // =2860515328
               	movk	x17, #0xaaaa, lsl #32
               	movk	x17, #0xa, lsl #48
               	orr	x0, x0, x17
               	stur	x0, [sp, #0x42]
               	add	x0, sp, #0x40
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xa                // =10
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldur	w0, [sp, #0x41]
               	sbfx	x0, x0, #0, #30
               	cmn	w0, #0x1
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldur	x0, [x0, #0x2]
               	sbfx	x0, x0, #22, #30
               	mov	x17, #-0x5556           // =-21846
               	movk	x17, #0xeaaa, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0xd                // =13
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	str	w0, [sp, #0x10]
               	ldurh	w0, [sp, #0x11]
               	and	x0, x0, #0xffffffffffff8000
               	orr	x0, x0, #0x7ffe
               	sturh	w0, [sp, #0x11]
               	mov	x0, #0x3                // =3
               	strb	w0, [sp, #0x13]
               	add	x0, sp, #0x10
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldurh	w0, [sp, #0x11]
               	sbfx	x0, x0, #0, #15
               	cmn	w0, #0x2
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	str	wzr, [sp, #0x58]
               	str	x0, [sp, #0x50]
               	ldur	x0, [sp, #0x51]
               	and	x0, x0, #0xf000000000000000
               	orr	x0, x0, #0xffffffffffffff
               	stur	x0, [sp, #0x51]
               	mov	x0, #0x2                // =2
               	strb	w0, [sp, #0x59]
               	add	x0, sp, #0x50
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldur	x0, [sp, #0x51]
               	sbfx	x0, x0, #0, #60
               	mov	x17, #0xffffffffffffff  // =72057594037927935
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0x1                // =1
               	str	wzr, [sp, #0x68]
               	mov	x1, #0x1                // =1
               	str	wzr, [sp, #0x78]
               	str	wzr, [sp, #0x88]
               	mov	x2, #0x1                // =1
               	movk	x2, #0xffff, lsl #32
               	movk	x2, #0x3fff, lsl #48
               	str	x1, [sp, #0x70]
               	str	x0, [sp, #0x60]
               	mov	x0, #0x3fffffff         // =1073741823
               	str	x2, [sp, #0x80]
               	ldur	w1, [sp, #0x71]
               	and	x1, x1, #0xffffffffc0000000
               	orr	x1, x1, x0
               	stur	w1, [sp, #0x71]
               	ldur	w1, [sp, #0x61]
               	and	x1, x1, #0xffffffffc0000000
               	orr	x0, x1, x0
               	stur	w0, [sp, #0x61]
               	mov	x0, #0xaaaa             // =43690
               	movk	x0, #0x2aaa, lsl #16
               	str	w0, [sp, #0x88]
               	ldur	x0, [sp, #0x74]
               	and	x1, x0, #0xfffffff00000003f
               	mov	x0, #0xaa80             // =43648
               	movk	x0, #0xaaaa, lsl #16
               	movk	x0, #0xa, lsl #32
               	orr	x1, x1, x0
               	stur	x1, [sp, #0x74]
               	ldur	x1, [sp, #0x64]
               	and	x1, x1, #0xfffffff00000003f
               	orr	x0, x1, x0
               	stur	x0, [sp, #0x64]
               	add	x0, sp, #0x60
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x70
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	add	x0, sp, #0x80
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0xc                // =12
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x10               // =16
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldur	w0, [sp, #0x61]
               	sbfx	x0, x0, #0, #30
               	cmn	w0, #0x1
               	b.ne	<addr>
               	ldur	x0, [sp, #0x74]
               	sbfx	x0, x0, #6, #30
               	mov	x17, #-0x5556           // =-21846
               	movk	x17, #0xeaaa, lsl #16
               	cmp	w0, w17
               	b.ne	<addr>
               	ldr	w0, [sp, #0x84]
               	sbfx	x0, x0, #0, #30
               	cmn	w0, #0x1
               	b.ne	<addr>
               	ldr	w0, [sp, #0x88]
               	sbfx	x0, x0, #0, #30
               	mov	x17, #-0x5556           // =-21846
               	movk	x17, #0xeaaa, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x11               // =17
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w0, [x0]
               	sbfx	x0, x0, #0, #15
               	cmp	w0, #0x6a
               	b.ne	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0]
               	sbfx	x1, x1, #0, #15
               	cmn	w1, #0x1
               	b.ne	<addr>
               	ldrh	w0, [x0, #0x2]
               	sbfx	x0, x0, #0, #15
               	cmp	w0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w1, [x0]
               	ldrb	w0, [x0, #0x2]
               	orr	x0, x1, x0, lsl #16
               	sbfx	x0, x0, #0, #22
               	mov	x17, #-0x4240           // =-16960
               	movk	x17, #0xfff0, lsl #16
               	cmp	w0, w17
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w0, [x0]
               	sbfx	x0, x0, #0, #15
               	cmn	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrh	w0, [x0]
               	sbfx	x0, x0, #0, #15
               	cmn	w0, #0x3
               	b.eq	<addr>
               	mov	x0, #0x16               // =22
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7ffd             // =32765
               	strh	w0, [sp, #0x18]
               	add	x0, sp, #0x18
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x2                // =2
               	bl	<addr>
               	sxtw	x0, w0
               	cbnz	x0, <addr>
               	ldrb	w0, [sp, #0x18]
               	cmp	w0, #0xfd
               	b.eq	<addr>
               	mov	x0, #0x17               // =23
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x90
               	ldp	x29, x30, [sp], #0x10
               	ret
