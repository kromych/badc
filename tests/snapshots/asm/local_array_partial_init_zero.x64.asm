
local_array_partial_init_zero.x64:	file format elf64-x86-64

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
               	subq	$0xb8, %rsp
               	movl	$0xa0, %ecx
               	leaq	(%rsp), %rdx
               	xorl	%eax, %eax
               	movl	$0xdeadbeef, %r11d      # imm = 0xDEADBEEF
               	vmovd	%r11d, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm0, (%rsi)
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	(%rsp), %rsi
               	movl	(%rsp), %eax
               	movl	0x9c(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	%eax, 0xa0(%rsp)
               	movl	0xa0(%rsp), %eax
               	leaq	0x38(%rsp), %rdx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rdx)
               	vmovups	%ymm14, 0x20(%rdx)
               	vmovups	%ymm14, 0x40(%rdx)
               	movl	$0x0, 0x60(%rdx)
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movl	0x38(%rsp,%rax,4), %edi
               	addl	%edi, %ecx
               	incq	%rax
               	vzeroupper
               	cmpl	$0x19, %eax
               	jl	<addr>
               	movl	$0xa0, %edx
               	xorl	%eax, %eax
               	movl	$0x12345678, %r11d      # imm = 0x12345678
               	vmovd	%r11d, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm0, (%rdi)
               	addq	$0x20, %rax
               	cmpq	%rdx, %rax
               	jne	<addr>
               	vzeroupper
               	movl	(%rsp), %eax
               	movl	0x9c(%rsp), %edx
               	addl	%edx, %eax
               	movl	%eax, 0xa8(%rsp)
               	movl	0xa8(%rsp), %eax
               	leaq	0x38(%rsp), %rsi
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rsi)
               	vmovups	%ymm14, 0x20(%rsi)
               	vmovups	%ymm14, 0x40(%rsi)
               	movl	$0x0, 0x60(%rsi)
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	movl	0x38(%rsp,%rax,4), %edi
               	addl	%edi, %edx
               	incq	%rax
               	vzeroupper
               	nop
               	cmpl	$0x19, %eax
               	jl	<addr>
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0xb8, %rsp
               	retq
               	testl	%edx, %edx
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0xb8, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0xb8, %rsp
               	retq
