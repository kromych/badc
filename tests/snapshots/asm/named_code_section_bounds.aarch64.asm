
named_code_section_bounds.aarch64:	file format elf64-littleaarch64

Disassembly of section probe_code:

<first>:
               	add	x0, x0, #0x1
               	ret

<second>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	bl	<addr>
               	lsl	x0, x0, #1
               	ldp	x29, x30, [sp], #0x10
               	ret

Disassembly of section .text:

<__stop_probe_code>:
		...

<outside>:
               	sub	x0, x0, #0x1
               	ret

<main>:
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	cmp	x1, x0
               	b.lo	<addr>
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	cmp	x1, x2
               	b.hs	<addr>
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	cmp	x1, x0
               	b.lo	<addr>
               	cmp	x1, x2
               	b.lo	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	cmp	x1, x0
               	b.lo	<addr>
               	cmp	x1, x2
               	b.hs	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	mov	x0, #0x0                // =0
               	ret
