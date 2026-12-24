
nested_struct_array_initializer.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	cmpl	$0x64, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	cmpl	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x11, %eax
               	retq
               	cmpl	$0xc8, <rip> # <addr>
               	je	<addr>
               	movl	$0x12, %eax
               	retq
               	cmpl	$0xa, <rip> # <addr>
               	je	<addr>
               	movl	$0x15, %eax
               	retq
               	cmpl	$0x14, <rip> # <addr>
               	je	<addr>
               	movl	$0x16, %eax
               	retq
               	cmpl	$0x1e, <rip> # <addr>
               	je	<addr>
               	movl	$0x17, %eax
               	retq
               	cmpl	$0x28, <rip> # <addr>
               	je	<addr>
               	movl	$0x18, %eax
               	retq
               	cmpl	$0x7, <rip> # <addr>
               	je	<addr>
               	movl	$0x1f, %eax
               	retq
               	cmpl	$0x8, <rip> # <addr>
               	je	<addr>
               	movl	$0x20, %eax
               	retq
               	cmpl	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x21, %eax
               	retq
               	cmpl	$0xb, <rip> # <addr>
               	je	<addr>
               	movl	$0x22, %eax
               	retq
               	cmpl	$0xd, <rip> # <addr>
               	je	<addr>
               	movl	$0x23, %eax
               	retq
               	cmpl	$0x11, <rip> # <addr>
               	je	<addr>
               	movl	$0x24, %eax
               	retq
               	cmpl	$0x13, <rip> # <addr>
               	je	<addr>
               	movl	$0x25, %eax
               	retq
               	xorl	%eax, %eax
               	retq
