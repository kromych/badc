
packed_nested_static_member.x64:	file format elf64-x86-64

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

<write_rw>:
               	movl	$0x28, <rip> # <addr>
               	movw	$0x29, <rip> # <addr>
               	movl	$0x2a, <rip> # <addr>
               	retq

<grid_sum>:
               	movslq	%edi, %rdi
               	leaq	<rip>, %rax # <addr>
               	imulq	$0x19, %rdi, %rcx
               	addq	%rax, %rcx
               	leal	0xa(%rdi), %eax
               	movl	%eax, 0x1(%rcx)
               	movw	$0x14, <rip> # <addr>
               	addl	$0x14, %eax
               	retq

<main>:
               	pushq	%rax
               	movl	$0x28, %edi
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x28, %eax
               	jne	<addr>
               	movswq	<rip>, %rax # <addr>
               	cmpl	$0x29, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x2a, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %edi
               	callq	<addr>
               	cmpl	$0x1f, %eax
               	jne	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	cmpl	$0x1e, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
