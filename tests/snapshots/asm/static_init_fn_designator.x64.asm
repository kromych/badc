
static_init_fn_designator.x64:	file format elf64-x86-64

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

<two>:
               	movl	$0x2, %eax
               	retq

<three>:
               	movl	$0x3, %eax
               	retq

<main>:
               	pushq	%rax
               	callq	*<rip> # <addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	callq	*<rip> # <addr>
               	cmpl	$0x2, %eax
               	jne	<addr>
               	callq	*<rip> # <addr>
               	cmpl	$0x3, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	callq	*<rip> # <addr>
               	cmpl	$0x3, %eax
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
