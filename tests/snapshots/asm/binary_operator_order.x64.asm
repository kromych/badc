
binary_operator_order.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movl	$0x1, <rip> # <addr>
               	movl	$0x2, <rip> # <addr>
               	movl	$0x1, <rip> # <addr>
               	movl	$0x2, <rip> # <addr>
               	movl	<rip>, %ecx # <addr>
               	cmpl	$0x2, %ecx
               	je	<addr>
               	movl	$0x16, %eax
               	retq
               	leal	-0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	subl	$0x2, %ecx
               	jne	<addr>
               	cmpl	$0x1, %edx
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpl	$0x1, %ecx
               	je	<addr>
               	movl	$0x17, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movl	$0x1, <rip> # <addr>
               	movl	$0x1, (%rcx,%rax,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x2, (%rcx,%rdx,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x3, (%rcx,%rdx,4)
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x19, %eax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	%eax, (%rcx,%rax,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%eax, (%rcx,%rdx,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x4, (%rcx,%rdx,4)
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x1b, %eax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	$0x1, (%rcx,%rax,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%eax, (%rcx,%rdx,4)
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x1c, %eax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	%eax, (%rcx,%rax,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%eax, (%rcx,%rdx,4)
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x1d, %eax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	$0x6, (%rcx,%rax,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x1, (%rcx,%rdx,4)
               	movslq	<rip>, %rdx # <addr>
               	cmpl	$0x2, %edx
               	je	<addr>
               	movl	$0x1e, %eax
               	retq
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x6, (%rcx,%rdx,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x3, (%rcx,%rdx,4)
               	movslq	<rip>, %rdx # <addr>
               	cmpl	$0x4, %edx
               	je	<addr>
               	movl	$0x1f, %eax
               	retq
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x6, (%rcx,%rdx,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x3, (%rcx,%rdx,4)
               	movslq	<rip>, %rdx # <addr>
               	cmpl	$0x6, %edx
               	je	<addr>
               	movl	$0x20, %eax
               	retq
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x6, (%rcx,%rdx,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x6, (%rcx,%rdx,4)
               	cmpl	$0x8, <rip> # <addr>
               	je	<addr>
               	movl	$0x21, %eax
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	%eax, (%rcx,%rax,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	%eax, (%rcx,%rdx,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x1, (%rcx,%rdx,4)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movl	$0x1, (%rcx,%rdx,4)
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x22, %eax
               	retq
               	retq
