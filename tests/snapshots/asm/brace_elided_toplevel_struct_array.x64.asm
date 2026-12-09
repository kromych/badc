
brace_elided_toplevel_struct_array.x64:	file format elf64-x86-64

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
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	$0x1e, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpl	$0x18, <rip> # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	xorl	%eax, %eax
               	retq
