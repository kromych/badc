
posix_unix_headers.x64:	file format elf64-x86-64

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
               	subq	$0x88, %rsp
               	leaq	%cs:(%rsp), %rcx
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rax
               	cmpq	$0x80, %rax
               	jne	<addr>
               	vzeroupper
               	movzbq	(%rsp), %rax
               	orl	$0x8, %eax
               	movb	%al, (%rsp)
               	orb	$0x1, 0x5(%rsp)
               	testb	$0x10, %al
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x88, %rsp
               	retq
               	andl	$-0x9, %eax
               	movb	%al, (%rsp)
               	testb	$0x8, %al
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x88, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x88, %rsp
               	retq
