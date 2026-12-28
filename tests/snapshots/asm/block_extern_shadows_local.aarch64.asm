
block_extern_shadows_local.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0xc]
               	mov	x2, #0x7                // =7
               	str	w2, [x0, #0xc]
               	add	x0, x1, #0x5
               	cmp	w0, #0x69
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x14]
               	add	x0, x0, #0x9
               	cmp	w0, #0x40
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	ret
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x10]
               	add	x0, x0, #0x3
               	cmp	w0, #0x50
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ret
               	mov	x0, #0x0                // =0
               	ret
