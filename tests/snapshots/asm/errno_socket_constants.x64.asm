
errno_socket_constants.x64:	file format elf64-x86-64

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
               	xorl	%edx, %edx
               	leaq	<rip>, %rcx
               	cmpl	$0x0, (%rcx,%rdx,4)
               	jle	<addr>
               	leaq	0x1(%rdx), %rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	movl	%cs:(%rcx,%rdx,4), %esi
               	cmpl	(%rcx,%rax,4), %esi
               	je	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	incq	%rdx
               	cmpl	$0x10, %edx
               	jl	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x2, %eax
               	retq
               	movl	$0x1, %eax
               	retq
