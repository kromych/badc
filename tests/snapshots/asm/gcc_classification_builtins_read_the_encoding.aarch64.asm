
gcc_classification_builtins_read_the_encoding.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x950
               	str	wzr, [sp, #0x20]
               	adrp	x16, <page>
               	ldr	s0, [x16]
               	str	s0, [sp, #0x28]
               	mov	x16, #0x800000          // =8388608
               	fmov	s0, w16
               	str	s0, [sp, #0x30]
               	adrp	x16, <page>
               	ldr	s0, [x16, #0x4]
               	str	s0, [sp, #0x38]
               	mov	x16, #0x7f800000        // =2139095040
               	fmov	s0, w16
               	str	s0, [sp, #0x40]
               	mov	x16, #0x7fc00000        // =2143289344
               	fmov	s0, w16
               	str	s0, [sp, #0x48]
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x1, hi
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x2, eq
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x3, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x4, lo
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	lsr	x0, x0, #31
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	s0, [sp, #0x20]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x2d0]
               	str	w2, [sp, #0x2d4]
               	str	w3, [sp, #0x2d8]
               	str	w4, [sp, #0x2dc]
               	str	w5, [sp, #0x2e0]
               	str	w6, [sp, #0x2e4]
               	str	w0, [sp, #0x2e8]
               	str	xzr, [sp, #0x2f0]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x2f8]
               	str	xzr, [sp, #0x300]
               	mov	x0, #0xe                // =14
               	str	w0, [sp, #0x308]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x2d0
               	add	x1, sp, #0x2f0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x1, hi
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x2, eq
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x3, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x4, lo
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	lsr	x0, x0, #31
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	s0, [sp, #0x20]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x310]
               	str	w2, [sp, #0x314]
               	str	w3, [sp, #0x318]
               	str	w4, [sp, #0x31c]
               	str	w5, [sp, #0x320]
               	str	w6, [sp, #0x324]
               	str	w0, [sp, #0x328]
               	str	xzr, [sp, #0x330]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x338]
               	str	x0, [sp, #0x340]
               	mov	x0, #0xe                // =14
               	str	w0, [sp, #0x348]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x310
               	add	x1, sp, #0x330
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x1, hi
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x2, eq
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x3, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x4, lo
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	lsr	x0, x0, #31
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	s0, [sp, #0x28]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x350]
               	str	w2, [sp, #0x354]
               	str	w3, [sp, #0x358]
               	str	w4, [sp, #0x35c]
               	str	w5, [sp, #0x360]
               	str	w6, [sp, #0x364]
               	str	w0, [sp, #0x368]
               	str	xzr, [sp, #0x370]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x378]
               	str	xzr, [sp, #0x380]
               	mov	x0, #0xd                // =13
               	str	w0, [sp, #0x388]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x350
               	add	x1, sp, #0x370
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x1, hi
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x2, eq
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x0, d0
               	and	x3, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #63
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x4, lo
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x0, x0, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	s0, [sp, #0x28]
               	fcvt	d0, s0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x390]
               	str	w2, [sp, #0x394]
               	str	w3, [sp, #0x398]
               	str	w4, [sp, #0x39c]
               	str	w5, [sp, #0x3a0]
               	str	w6, [sp, #0x3a4]
               	str	w0, [sp, #0x3a8]
               	str	xzr, [sp, #0x3b0]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x3b8]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x3c0]
               	mov	x0, #0xc                // =12
               	str	w0, [sp, #0x3c8]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x390
               	add	x1, sp, #0x3b0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x1, hi
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x2, eq
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x3, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x4, lo
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	lsr	x0, x0, #31
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	s0, [sp, #0x30]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x3d0]
               	str	w2, [sp, #0x3d4]
               	str	w3, [sp, #0x3d8]
               	str	w4, [sp, #0x3dc]
               	str	w5, [sp, #0x3e0]
               	str	w6, [sp, #0x3e4]
               	str	w0, [sp, #0x3e8]
               	str	xzr, [sp, #0x3f0]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x3f8]
               	mov	x0, #0x100000001        // =4294967297
               	str	x0, [sp, #0x400]
               	mov	x0, #0xc                // =12
               	str	w0, [sp, #0x408]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x3d0
               	add	x1, sp, #0x3f0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x1, hi
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x2, eq
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x3, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x4, lo
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	lsr	x0, x0, #31
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	s0, [sp, #0x38]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x410]
               	str	w2, [sp, #0x414]
               	str	w3, [sp, #0x418]
               	str	w4, [sp, #0x41c]
               	str	w5, [sp, #0x420]
               	str	w6, [sp, #0x424]
               	str	w0, [sp, #0x428]
               	str	xzr, [sp, #0x430]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x438]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x440]
               	mov	x0, #0xc                // =12
               	str	w0, [sp, #0x448]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x410
               	add	x1, sp, #0x430
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x1, hi
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x2, eq
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x3, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x4, lo
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	lsr	x0, x0, #31
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	s0, [sp, #0x40]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x450]
               	str	w2, [sp, #0x454]
               	str	w3, [sp, #0x458]
               	str	w4, [sp, #0x45c]
               	str	w5, [sp, #0x460]
               	str	w6, [sp, #0x464]
               	str	w0, [sp, #0x468]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x470]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x478]
               	str	xzr, [sp, #0x480]
               	mov	x0, #0xb                // =11
               	str	w0, [sp, #0x488]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x450
               	add	x1, sp, #0x470
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x1, hi
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x2, eq
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x3, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x4, lo
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	lsr	x0, x0, #31
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	s0, [sp, #0x40]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x490]
               	str	w2, [sp, #0x494]
               	str	w3, [sp, #0x498]
               	str	w4, [sp, #0x49c]
               	str	w5, [sp, #0x4a0]
               	str	w6, [sp, #0x4a4]
               	str	w0, [sp, #0x4a8]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x4b0]
               	mov	x0, #0xffffffff         // =4294967295
               	str	x0, [sp, #0x4b8]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x4c0]
               	mov	x0, #0xb                // =11
               	str	w0, [sp, #0x4c8]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x490
               	add	x1, sp, #0x4b0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x1, hi
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x2, eq
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x3, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x4, lo
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	lsr	x0, x0, #31
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	s0, [sp, #0x48]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x4d0]
               	str	w2, [sp, #0x4d4]
               	str	w3, [sp, #0x4d8]
               	str	w4, [sp, #0x4dc]
               	str	w5, [sp, #0x4e0]
               	str	w6, [sp, #0x4e4]
               	str	w0, [sp, #0x4e8]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x4f0]
               	str	xzr, [sp, #0x4f8]
               	str	xzr, [sp, #0x500]
               	mov	x0, #0xa                // =10
               	str	w0, [sp, #0x508]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x4d0
               	add	x1, sp, #0x4f0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x1, hi
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x2, eq
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x3, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x4, lo
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	lsr	x0, x0, #31
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	s0, [sp, #0x48]
               	fneg	s0, s0
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x510]
               	str	w2, [sp, #0x514]
               	str	w3, [sp, #0x518]
               	str	w4, [sp, #0x51c]
               	str	w5, [sp, #0x520]
               	str	w6, [sp, #0x524]
               	str	w0, [sp, #0x528]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x530]
               	str	xzr, [sp, #0x538]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x540]
               	mov	x0, #0xa                // =10
               	str	w0, [sp, #0x548]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x510
               	add	x1, sp, #0x530
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	str	xzr, [sp, #0x50]
               	mov	x16, #0x10000000000000  // =4503599627370496
               	fmov	d0, x16
               	mov	x16, #0x4000000000000   // =1125899906842624
               	fmov	d1, x16
               	str	d1, [sp, #0x58]
               	str	d0, [sp, #0x60]
               	mov	x16, #0x7fefffffffffffff // =9218868437227405311
               	fmov	d0, x16
               	str	d0, [sp, #0x68]
               	mov	x16, #0x7ff0000000000000 // =9218868437227405312
               	fmov	d0, x16
               	str	d0, [sp, #0x70]
               	mov	x16, #0x7ff8000000000000 // =9221120237041090560
               	fmov	d0, x16
               	str	d0, [sp, #0x78]
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x1, hi
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x2, eq
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x3, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #63
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x4, lo
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x0, x0, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	d0, [sp, #0x50]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x550]
               	str	w2, [sp, #0x554]
               	str	w3, [sp, #0x558]
               	str	w4, [sp, #0x55c]
               	str	w5, [sp, #0x560]
               	str	w6, [sp, #0x564]
               	str	w0, [sp, #0x568]
               	str	xzr, [sp, #0x570]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x578]
               	str	x0, [sp, #0x580]
               	mov	x0, #0xe                // =14
               	str	w0, [sp, #0x588]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x550
               	add	x1, sp, #0x570
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	d0, [sp, #0x58]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x1, hi
               	ldr	d0, [sp, #0x58]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x2, eq
               	ldr	d0, [sp, #0x58]
               	fmov	x0, d0
               	and	x3, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #63
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	d0, [sp, #0x58]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x4, lo
               	ldr	d0, [sp, #0x58]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x0, x0, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	d0, [sp, #0x58]
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	d0, [sp, #0x58]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x590]
               	str	w2, [sp, #0x594]
               	str	w3, [sp, #0x598]
               	str	w4, [sp, #0x59c]
               	str	w5, [sp, #0x5a0]
               	str	w6, [sp, #0x5a4]
               	str	w0, [sp, #0x5a8]
               	str	xzr, [sp, #0x5b0]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x5b8]
               	str	xzr, [sp, #0x5c0]
               	mov	x0, #0xd                // =13
               	str	w0, [sp, #0x5c8]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x590
               	add	x1, sp, #0x5b0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x1, hi
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x2, eq
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x3, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #63
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x4, lo
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x0, x0, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	d0, [sp, #0x58]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x5d0]
               	str	w2, [sp, #0x5d4]
               	str	w3, [sp, #0x5d8]
               	str	w4, [sp, #0x5dc]
               	str	w5, [sp, #0x5e0]
               	str	w6, [sp, #0x5e4]
               	str	w0, [sp, #0x5e8]
               	str	xzr, [sp, #0x5f0]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x5f8]
               	str	x0, [sp, #0x600]
               	mov	x0, #0xd                // =13
               	str	w0, [sp, #0x608]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x5d0
               	add	x1, sp, #0x5f0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	d0, [sp, #0x60]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x1, hi
               	ldr	d0, [sp, #0x60]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x2, eq
               	ldr	d0, [sp, #0x60]
               	fmov	x0, d0
               	and	x3, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #63
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	d0, [sp, #0x60]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x4, lo
               	ldr	d0, [sp, #0x60]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x0, x0, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	d0, [sp, #0x60]
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	d0, [sp, #0x60]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x610]
               	str	w2, [sp, #0x614]
               	str	w3, [sp, #0x618]
               	str	w4, [sp, #0x61c]
               	str	w5, [sp, #0x620]
               	str	w6, [sp, #0x624]
               	str	w0, [sp, #0x628]
               	str	xzr, [sp, #0x630]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x638]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x640]
               	mov	x0, #0xc                // =12
               	str	w0, [sp, #0x648]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x610
               	add	x1, sp, #0x630
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x1, hi
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x2, eq
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x3, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #63
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x4, lo
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x0, x0, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	d0, [sp, #0x68]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x650]
               	str	w2, [sp, #0x654]
               	str	w3, [sp, #0x658]
               	str	w4, [sp, #0x65c]
               	str	w5, [sp, #0x660]
               	str	w6, [sp, #0x664]
               	str	w0, [sp, #0x668]
               	str	xzr, [sp, #0x670]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x678]
               	mov	x0, #0x100000001        // =4294967297
               	str	x0, [sp, #0x680]
               	mov	x0, #0xc                // =12
               	str	w0, [sp, #0x688]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x650
               	add	x1, sp, #0x670
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	d0, [sp, #0x70]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x1, hi
               	ldr	d0, [sp, #0x70]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x2, eq
               	ldr	d0, [sp, #0x70]
               	fmov	x0, d0
               	and	x3, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #63
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	d0, [sp, #0x70]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x4, lo
               	ldr	d0, [sp, #0x70]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x0, x0, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	d0, [sp, #0x70]
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	d0, [sp, #0x70]
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x690]
               	str	w2, [sp, #0x694]
               	str	w3, [sp, #0x698]
               	str	w4, [sp, #0x69c]
               	str	w5, [sp, #0x6a0]
               	str	w6, [sp, #0x6a4]
               	str	w0, [sp, #0x6a8]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x6b0]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x6b8]
               	str	xzr, [sp, #0x6c0]
               	mov	x0, #0xb                // =11
               	str	w0, [sp, #0x6c8]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x690
               	add	x1, sp, #0x6b0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x1, hi
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x2, eq
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x3, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #63
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x4, lo
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x0, x0, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	d0, [sp, #0x70]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x6d0]
               	str	w2, [sp, #0x6d4]
               	str	w3, [sp, #0x6d8]
               	str	w4, [sp, #0x6dc]
               	str	w5, [sp, #0x6e0]
               	str	w6, [sp, #0x6e4]
               	str	w0, [sp, #0x6e8]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x6f0]
               	mov	x0, #0xffffffff         // =4294967295
               	str	x0, [sp, #0x6f8]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x700]
               	mov	x0, #0xb                // =11
               	str	w0, [sp, #0x708]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x6d0
               	add	x1, sp, #0x6f0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x1, hi
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x2, eq
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x3, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x3, x17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #63
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	cset	x4, lo
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x10000000000000  // =4503599627370496
               	sub	x0, x0, x17
               	mov	x17, #0x7fe0000000000000 // =9214364837600034816
               	cmp	x0, x17
               	cset	x5, lo
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x0, d0
               	lsr	x0, x0, #63
               	cmp	w0, #0x0
               	cset	x6, ne
               	ldr	d0, [sp, #0x78]
               	fneg	d0, d0
               	fmov	x0, d0
               	and	x0, x0, #0x7fffffffffffffff
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	str	w1, [sp, #0x710]
               	str	w2, [sp, #0x714]
               	str	w3, [sp, #0x718]
               	str	w4, [sp, #0x71c]
               	str	w5, [sp, #0x720]
               	str	w6, [sp, #0x724]
               	str	w0, [sp, #0x728]
               	mov	x0, #0x1                // =1
               	str	x0, [sp, #0x730]
               	str	xzr, [sp, #0x738]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x740]
               	mov	x0, #0xa                // =10
               	str	w0, [sp, #0x748]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x710
               	add	x1, sp, #0x730
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	mov	x0, #0x100000000        // =4294967296
               	stp	xzr, x0, [x29, #-0x200]
               	mov	x1, #0x100000000        // =4294967296
               	str	x1, [sp, #0x760]
               	mov	x0, #0xe                // =14
               	str	w0, [sp, #0x768]
               	stp	xzr, x1, [x29, #-0x1e0]
               	str	x1, [sp, #0x780]
               	str	w0, [sp, #0x788]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x750
               	add	x1, sp, #0x770
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	mov	x0, #0x100000000        // =4294967296
               	stp	xzr, x0, [x29, #-0x1c0]
               	str	xzr, [sp, #0x7a0]
               	mov	x0, #0xd                // =13
               	str	w0, [sp, #0x7a8]
               	mov	x1, #0x100000000        // =4294967296
               	stp	xzr, x1, [x29, #-0x1a0]
               	str	xzr, [sp, #0x7c0]
               	str	w0, [sp, #0x7c8]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x790
               	add	x1, sp, #0x7b0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	mov	x0, #0x100000000        // =4294967296
               	stp	xzr, x0, [x29, #-0x180]
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x7e0]
               	mov	x0, #0xc                // =12
               	str	w0, [sp, #0x7e8]
               	mov	x1, #0x100000000        // =4294967296
               	stp	xzr, x1, [x29, #-0x160]
               	mov	x1, #0x1                // =1
               	str	x1, [sp, #0x800]
               	str	w0, [sp, #0x808]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x7d0
               	add	x1, sp, #0x7f0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	mov	x0, #0x100000000        // =4294967296
               	stp	xzr, x0, [x29, #-0x140]
               	mov	x1, #0x100000001        // =4294967297
               	str	x1, [sp, #0x820]
               	mov	x0, #0xc                // =12
               	str	w0, [sp, #0x828]
               	mov	x1, #0x100000000        // =4294967296
               	stp	xzr, x1, [x29, #-0x120]
               	mov	x1, #0x100000001        // =4294967297
               	str	x1, [sp, #0x840]
               	str	w0, [sp, #0x848]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x810
               	add	x1, sp, #0x830
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	mov	x0, #0x100000000        // =4294967296
               	mov	x1, #0xffffffff         // =4294967295
               	stp	x0, x1, [x29, #-0x100]
               	str	x0, [sp, #0x860]
               	mov	x0, #0xb                // =11
               	str	w0, [sp, #0x868]
               	mov	x1, #0x100000000        // =4294967296
               	str	x1, [sp, #0x870]
               	mov	x1, #0xffffffff         // =4294967295
               	str	x1, [sp, #0x878]
               	mov	x1, #0x100000000        // =4294967296
               	str	x1, [sp, #0x880]
               	str	w0, [sp, #0x888]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x850
               	add	x1, sp, #0x870
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	mov	x0, #0x1                // =1
               	stp	x0, xzr, [x29, #-0xc0]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x8a0]
               	mov	x0, #0xa                // =10
               	str	w0, [sp, #0x8a8]
               	mov	x1, #0x1                // =1
               	stp	x1, xzr, [x29, #-0xa0]
               	mov	x1, #0x100000000        // =4294967296
               	str	x1, [sp, #0x8c0]
               	str	w0, [sp, #0x8c8]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x890
               	add	x1, sp, #0x8b0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	add	sp, sp, #0x950
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x7fa00000         // =2141192192
               	str	w0, [sp, #0x8]
               	ldr	s0, [sp, #0x8]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x1, hi
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x2, eq
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x3, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w3, w17
               	cset	x3, eq
               	mov	x4, #0x1                // =1
               	lsr	x0, x0, #31
               	sub	x0, x4, x0, lsl #1
               	mul	x3, x3, x0
               	ldr	s0, [sp, #0x8]
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	cset	x4, lo
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	sub	x0, x0, #0x800, lsl #12 // =0x800000
               	mov	x17, #0x7f000000        // =2130706432
               	cmp	x0, x17
               	cset	x5, lo
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	lsr	x0, x0, #31
               	cmp	w0, #0x0
               	cset	x6, ne
               	str	s0, [sp, #0x18]
               	ldr	w0, [sp, #0x18]
               	and	x0, x0, #0x7fffffff
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ls	<addr>
               	mov	x0, #0xa                // =10
               	stp	w1, w2, [x29, #-0x80]
               	stp	w3, w4, [x29, #-0x78]
               	stp	w5, w6, [x29, #-0x70]
               	str	w0, [sp, #0x8e8]
               	mov	x0, #0x1                // =1
               	stp	x0, xzr, [x29, #-0x60]
               	str	xzr, [sp, #0x900]
               	mov	x0, #0xa                // =10
               	str	w0, [sp, #0x908]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x8d0
               	add	x1, sp, #0x8f0
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	mov	x0, #0x1                // =1
               	stp	x0, xzr, [x29, #-0x40]
               	str	xzr, [sp, #0x920]
               	mov	x0, #0xa                // =10
               	str	w0, [sp, #0x928]
               	mov	x1, #0x1                // =1
               	stp	x1, xzr, [x29, #-0x20]
               	str	xzr, [sp, #0x940]
               	str	w0, [sp, #0x948]
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbnz	w0, <addr>
               	add	x0, sp, #0x910
               	add	x1, sp, #0x930
               	mov	x2, #0x1c               // =28
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	adrp	x1, <page>
               	ldrsw	x1, [x1, #0x20]
               	str	w1, [x0, #0x24]
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	cbz	x0, <addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x24]
               	add	x0, x0, #0x64
               	add	sp, sp, #0x950
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	mov	x1, #0x0                // =0
               	mov	x2, #0x4                // =4
               	str	w2, [x0, #0x28]
               	mov	x0, x1
               	add	sp, sp, #0x950
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x0, x17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	x0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x0, x17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	x0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x0, x17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	x0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x0, x17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	x0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x0, x17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	x0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x0, x17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	x0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x0, x17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	x0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x0, x17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	x0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7ff0000000000000 // =9218868437227405312
               	cmp	x0, x17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x10000000000000  // =4503599627370496
               	cmp	x0, x17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	x0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
               	mov	x17, #0x7f800000        // =2139095040
               	cmp	w0, w17
               	b.ne	<addr>
               	mov	x0, #0xb                // =11
               	b	<addr>
               	mov	x17, #0x800000          // =8388608
               	cmp	w0, w17
               	b.lo	<addr>
               	mov	x0, #0xc                // =12
               	b	<addr>
               	cmp	w0, #0x0
               	mov	x16, #0xd               // =13
               	mov	x17, #0xe               // =14
               	csel	x0, x16, x17, ne
               	b	<addr>
