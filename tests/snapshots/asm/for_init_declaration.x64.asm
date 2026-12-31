
for_init_declaration.x64:	file format elf64-x86-64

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
               	pushq	%rax
               	leaq	<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x200000001, %rax      # imm = 0x200000001
               	movq	%rax, <rip> # <addr>
               	movl	$0x4, <rip> # <addr>
               	xorl	%eax, %eax
               	leaq	0xc(%rdx), %rsi
               	movq	%rsi, %rdi
               	subq	%rdx, %rdi
               	xorl	%r8d, %r8d
               	cmpq	%rsi, %rdx
               	movq	%r8, %rsi
               	cmovbeq	%rdi, %rsi
               	shrq	$0x2, %rsi
               	leaq	0xc(%rdx), %r8
               	cmpq	$0x10, %rsi
               	jb	<addr>
               	movq	%rsi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rsi
               	shlq	$0x2, %rsi
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpaddd	(%rdx,%rcx), %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	vzeroupper
               	movq	%rax, %rsi
               	shlq	$0x2, %rsi
               	addq	%rdx, %rsi
               	cmpq	%r8, %rsi
               	jae	<addr>
               	addl	(%rsi), %ecx
               	incq	%rax
               	movq	%rax, %rsi
               	shlq	$0x2, %rsi
               	addq	%rdx, %rsi
               	cmpq	%r8, %rsi
               	jb	<addr>
               	cmpl	$0x7, %ecx
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	xorl	%esi, %esi
               	movabsq	$0x200000001, %rcx      # imm = 0x200000001
               	movq	%rcx, <rip> # <addr>
               	leaq	0xc(%rax), %rcx
               	movl	$0x4, <rip> # <addr>
               	cmpq	%rcx, %rax
               	jae	<addr>
               	addl	(%rax), %esi
               	addq	$0x4, %rax
               	cmpq	%rcx, %rax
               	jb	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
