
avx2_gathers_and_masked_transfers_follow_the_sdm.x64:	file format elf64-x86-64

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

<_mm_mask_i32gather_epi32>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i32gather_epi32>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movl	%cs:0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i32gather_epi32>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x60(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x20(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i32gather_epi32>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, %cs:-0x8(%rbp)
               	cmpl	$0x0, 0x20(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm_mask_i32gather_epi64>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i32gather_epi64>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movq	%cs:0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i32gather_epi64>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i32gather_epi64>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	movups	%xmm0, 0x60(%rsp)
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm_mask_i64gather_epi32>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i64gather_epi32>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vmovq	<rip>, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movl	%cs:0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i64gather_epi32>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x60, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, 0x20(%rsp)
               	movups	%xmm2, 0x30(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm1, (%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x20(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x30(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	movups	0x40(%rsp), %xmm0
               	leave
               	retq

<_mm256_i64gather_epi32>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x60, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, 0x20(%rsp)
               	movups	%xmm1, 0x30(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x20(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x30(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	movups	0x40(%rsp), %xmm0
               	leave
               	retq

<_mm_mask_i64gather_epi64>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i64gather_epi64>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movq	%cs:0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i64gather_epi64>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x60(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	0x60(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i64gather_epi64>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	0x60(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm_mask_i32gather_ps>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i32gather_ps>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movl	%cs:0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i32gather_ps>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x60(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x20(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i32gather_ps>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, %cs:-0x8(%rbp)
               	cmpl	$0x0, 0x20(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm_mask_i32gather_pd>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i32gather_pd>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movq	%cs:0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movslq	0x30(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i32gather_pd>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i32gather_pd>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	movups	%xmm0, 0x60(%rsp)
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movslq	0x60(%rsp,%rax,4), %rdx
               	imulq	%rsi, %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm_mask_i64gather_ps>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	%cs:(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i64gather_ps>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vmovq	<rip>, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movl	%cs:0x48(%rsp), %edx
               	movl	%edx, 0x20(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	(%rsp,%rax,4), %edx
               	movl	%edx, 0x48(%rsp)
               	cmpl	$0x0, 0x10(%rsp,%rax,4)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i64gather_ps>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x60, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, 0x20(%rsp)
               	movups	%xmm2, 0x30(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm1, (%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x20(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x30(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	movups	0x40(%rsp), %xmm0
               	leave
               	retq

<_mm256_i64gather_ps>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x60, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, 0x20(%rsp)
               	movups	%xmm1, 0x30(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	jmp	<addr>
               	movl	-0x8(%rbp), %edx
               	movl	%edx, 0x40(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x20(%rsp,%rax,4), %edx
               	movl	%edx, -0x8(%rbp)
               	cmpl	$0x0, 0x30(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movl	(%rdx), %r10d
               	movl	%r10d, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	movups	0x40(%rsp), %xmm0
               	leave
               	retq

<_mm_mask_i64gather_pd>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	movups	%xmm0, (%rsp)
               	movups	%xmm2, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm_i64gather_pd>:
               	subq	$0x58, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	movups	%xmm14, (%rsp)
               	movups	%xmm1, 0x10(%rsp)
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	movq	%cs:0x48(%rsp), %rdx
               	movq	%rdx, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, 0x48(%rsp)
               	cmpq	$0x0, 0x10(%rsp,%rax,8)
               	jge	<addr>
               	leaq	0x48(%rsp), %r11
               	movq	%rsi, %rdx
               	imulq	0x30(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	movq	%r10, -0x50(%rsp)
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	movq	-0x50(%rsp), %r10
               	jmp	<addr>
               	movups	0x20(%rsp), %xmm0
               	addq	$0x58, %rsp
               	retq

<_mm256_mask_i64gather_pd>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vmovups	%ymm0, (%rsp)
               	vmovups	%ymm2, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0x60(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	0x60(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<_mm256_i64gather_pd>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movslq	%esi, %rsi
               	vpcmpeqd	%ymm1, %ymm1, %ymm1
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, (%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	jmp	<addr>
               	movq	-0x8(%rbp), %rdx
               	movq	%rdx, 0x40(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x8(%rbp)
               	cmpq	$0x0, 0x20(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x8(%rbp), %r11
               	movq	%rsi, %rdx
               	imulq	0x60(%rsp,%rax,8), %rdx
               	addq	%rdi, %rdx
               	pushq	%r10
               	movq	(%rdx), %r10
               	movq	%r10, (%r11)
               	popq	%r10
               	jmp	<addr>
               	vzeroupper
               	vmovups	0x40(%rsp), %ymm0
               	leave
               	retq

<prepare>:
               	subq	$0x38, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%r9, 0x40(%rsp)
               	movslq	%r8d, %r12
               	movq	%rcx, %r14
               	movslq	%edx, %rbp
               	movq	%rsi, 0x48(%rsp)
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rbx)
               	movups	%xmm14, 0x10(%rbx)
               	movups	%xmm14, 0x20(%rbx)
               	movups	%xmm14, 0x30(%rbx)
               	movups	%xmm14, 0x40(%rbx)
               	movups	%xmm14, 0x50(%rbx)
               	movups	%xmm14, 0x60(%rbx)
               	movups	%xmm14, 0x70(%rbx)
               	movabsq	$0x2545f4914f6cdd1d, %rdx # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x40(%rbx,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x41(%rbx,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x42(%rbx,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x43(%rbx,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	xorl	%r15d, %r15d
               	movl	%ebp, %eax
               	shll	$0x3, %eax
               	decl	%eax
               	movslq	%eax, %rax
               	movq	$-0x1, %rcx
               	shlxq	%rax, %rcx, %r10
               	movq	%r10, 0x38(%rsp)
               	cmpl	0x48(%rsp), %r15d
               	jge	<addr>
               	movl	$0x1, %r13d
               	cmpl	$0x0, 0x40(%rsp)
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	shrq	$0x3e, %rax
               	testl	%eax, %eax
               	setne	%r13b
               	movzbq	%r13b, %r13
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1f8, %eax            # imm = 0x1F8
               	cltd
               	idivl	%r12d
               	movslq	%eax, %rcx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rsi
               	movq	%rcx, %rdi
               	shlq	%rdi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	subq	%rcx, %rdx
               	movl	%r14d, %ecx
               	imull	%r15d, %ecx
               	xorl	%eax, %eax
               	cmpl	%r14d, %eax
               	jge	<addr>
               	leal	(%rcx,%rax), %edi
               	movslq	%edi, %rdi
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rdx, %r10
               	movb	%r10b, (%rbx,%rdi)
               	incl	%eax
               	cmpl	%r14d, %eax
               	jl	<addr>
               	testq	%r13, %r13
               	je	<addr>
               	movq	0x38(%rsp), %rcx
               	movl	%ebp, %edi
               	imull	%r15d, %edi
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%rdi,%rax), %r10d
               	movslq	%r10d, %r10
               	movl	%eax, %r11d
               	shll	$0x3, %r11d
               	movslq	%r11d, %r11
               	shrxq	%r11, %rcx, %r11
               	movb	%r11b, 0x20(%rbx,%r10)
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	testq	%r13, %r13
               	je	<addr>
               	movq	%rdx, %rax
               	imulq	%r12, %rax
               	movq	$0x0, 0x58(%rsp)
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x200, %rcx            # imm = 0x200
               	leaq	(%rcx,%rax), %rsi
               	movq	%rbp, %rdx
               	leaq	0x58(%rsp), %rdi
               	callq	<addr>
               	movq	0x58(%rsp), %rdx
               	movl	%ebp, %ecx
               	imull	%r15d, %ecx
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%rcx,%rax), %edi
               	movslq	%edi, %rdi
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rdx, %r10
               	movb	%r10b, 0x60(%rbx,%rdi)
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	jmp	<addr>
               	leaq	0x40(%rbx), %rax
               	movq	$0x0, 0x58(%rsp)
               	movl	%ebp, %ecx
               	imull	%r15d, %ecx
               	movslq	%ecx, %rcx
               	leaq	(%rax,%rcx), %rsi
               	movq	%rbp, %rdx
               	leaq	0x58(%rsp), %rdi
               	callq	<addr>
               	movq	0x58(%rsp), %rdx
               	jmp	<addr>
               	movl	$0x7f, %ecx
               	jmp	<addr>
               	movl	$0x10000000, %edx       # imm = 0x10000000
               	jmp	<addr>
               	incl	%r15d
               	cmpl	0x48(%rsp), %r15d
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x38, %rsp
               	retq

<check_gathers>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x90, %rsp
               	pushq	%r14
               	pushq	%rbx
               	subq	$0x120, %rsp            # imm = 0x120
               	andq	$-0x20, %rsp
               	movq	%rdi, %r14
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	%cs:-0x88(%rbp), %edi
               	movl	%edi, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x80(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0xa0(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	xorl	%ebx, %ebx
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0xa0(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	%cs:-0x88(%rbp), %edi
               	movl	%edi, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	0x80(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0xa0(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	vmovups	0xc0(%rsp), %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0xc0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	0x80(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, 0x60(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0xa0(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x60(%rsp)
               	vmovups	%ymm0, 0xc0(%rsp)
               	leaq	0xa0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0x80(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0xa0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:0x60(%rsp,%rax,8), %rdi
               	movq	%rdi, %cs:-0x88(%rbp)
               	cmpq	$0x0, 0xc0(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0x80(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	vmovups	0xa0(%rsp), %ymm0
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x80(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0xa0(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xf0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xf0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0xa0(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	%cs:-0x88(%rbp), %edi
               	movl	%edi, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	0x80(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0xa0(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	vmovups	0xc0(%rsp), %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x20(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0xc0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	0x80(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, 0x60(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0xa0(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0x100(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x100(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x60(%rsp)
               	vmovups	%ymm0, 0xc0(%rsp)
               	leaq	0xa0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0x80(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0xa0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:0x60(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, 0xc0(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movslq	0x80(%rsp,%rax,4), %r10
               	addq	%r8, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	vmovups	0xa0(%rsp), %ymm0
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x40(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	%cs:0x80(%rsp,%rax,4), %edi
               	movl	%edi, %cs:-0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	%cs:-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0xa0(%rsp,%rax,8), %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm1, 0xa0(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x80(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0xa0(%rsp,%rax,8), %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0xc0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	0x80(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, 0x60(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0xa0(%rsp,%rax,8), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0xa0(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0xc0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	0x80(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, 0x60(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0xa0(%rsp,%rax,8), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	vmovups	0xc0(%rsp), %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	0x80(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0xa0(%rsp,%rax,8), %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xf0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xf0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovups	%ymm1, 0xa0(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edi
               	movl	%edi, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x80(%rsp,%rax,4), %edi
               	movl	%edi, -0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0xa0(%rsp,%rax,8), %r10
               	movl	(%r10), %r11d
               	movl	%r11d, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xf0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xf0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0xc0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	%cs:0x80(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, 0x60(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0xa0(%rsp,%rax,8), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0x100(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x100(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x1, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0xa0(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdi
               	movq	%rdi, 0xc0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:0x80(%rsp,%rax,8), %rdi
               	movq	%rdi, -0x88(%rbp)
               	cmpq	$0x0, 0x60(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %rdi
               	movq	%r8, %r10
               	addq	0xa0(%rsp,%rax,8), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rdi)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	vmovups	0xc0(%rsp), %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x40(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	%cs:-0x88(%rbp), %edx
               	movl	%edx, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	0x80(%rsp,%rax,4), %edx
               	movl	%edx, -0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0xa0(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movl	(%rdx), %r11d
               	movl	%r11d, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0xa0(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edx
               	movl	%edx, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	0x80(%rsp,%rax,4), %edx
               	movl	%edx, -0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0xa0(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movl	(%rdx), %r11d
               	movl	%r11d, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	vmovups	0xc0(%rsp), %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdx
               	movq	%rdx, 0xc0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	0x80(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x88(%rbp)
               	cmpq	$0x0, 0x60(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0xa0(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movq	(%rdx), %r11
               	movq	%r11, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x60(%rsp)
               	vmovups	%ymm0, 0xc0(%rsp)
               	leaq	0xa0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0x80(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdx
               	movq	%rdx, 0xa0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%cs:0x60(%rsp,%rax,8), %rdx
               	movq	%rdx, %cs:-0x88(%rbp)
               	cmpq	$0x0, 0xc0(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0x80(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movq	(%rdx), %r11
               	movq	%r11, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	vmovups	0xa0(%rsp), %ymm0
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edx
               	movl	%edx, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	%cs:0x80(%rsp,%rax,4), %edx
               	movl	%edx, -0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0xa0(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movl	(%rdx), %r11d
               	movl	%r11d, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0x100(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x100(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rcx)
               	vmovups	%ymm1, 0xa0(%rsp)
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	-0x88(%rbp), %edx
               	movl	%edx, 0xc0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	%cs:0x80(%rsp,%rax,4), %edx
               	movl	%edx, %cs:-0x88(%rbp)
               	cmpl	$0x0, 0x60(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0xa0(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movl	(%rdx), %r11d
               	movl	%r11d, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	vmovups	0xc0(%rsp), %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x40(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm1
               	movups	-0x60(%rbp), %xmm0
               	movups	-0x40(%rbp), %xmm2
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %r8
               	movups	%xmm2, 0x80(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0xc0(%rsp), %rcx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	movups	%xmm1, 0xa0(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	-0x88(%rbp), %rdx
               	movq	%rdx, 0xc0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	0x80(%rsp,%rax,8), %rdx
               	movq	%rdx, -0x88(%rbp)
               	cmpq	$0x0, 0x60(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0x88(%rbp), %r10
               	movslq	0xa0(%rsp,%rax,4), %rdx
               	shlq	%rdx
               	addq	%r8, %rdx
               	movq	(%rdx), %r11
               	movq	%r11, (%r10)
               	jmp	<addr>
               	vzeroupper
               	leaq	0x60(%rsp), %rax
               	movups	0xc0(%rsp), %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x20(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	0x60(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x60(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x100(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x100(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x100(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x100(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x20(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	0x60(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x60(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x20(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	0x80(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x80(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x40(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	0x60(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x60(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x20(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x20(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x40(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x4, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	0x60(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x60(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x20(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	0x80(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x80(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x40(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x4, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	0x60(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x60(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x1, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0xe0(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x20(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x20(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x2, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	movups	-0x80(%rbp), %xmm0
               	movups	-0x60(%rbp), %xmm2
               	movups	-0x40(%rbp), %xmm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%xmm1, %xmm15
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm15, %xmm0
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xc0(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x40(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%r14, %r9
               	leaq	-0x80(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x8, %edx
               	movl	$0x8, %ecx
               	movl	$0x8, %r8d
               	callq	<addr>
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	-0x60(%rbp), %ymm2
               	vmovups	-0x40(%rbp), %ymm1
               	testl	%r14d, %r14d
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovaps	%ymm1, %ymm15
               	vmovaps	%ymm0, %ymm1
               	vmovaps	%ymm15, %ymm0
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xc0(%rsp)
               	vzeroupper
               	leaq	0xc0(%rsp), %rax
               	leaq	0x60(%rsp), %rcx
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	vzeroupper
               	leaq	-0x80(%rbp), %rax
               	leaq	0x60(%rax), %rsi
               	leaq	0x60(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	movl	$0x2, %ecx
               	testl	%r14d, %r14d
               	cmoveq	%rcx, %rax
               	orl	%eax, %ebx
               	movq	%rbx, %rax
               	leaq	-0xa0(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x8, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vzeroupper
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	movups	%xmm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x2, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovq	<rip>, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	vzeroupper
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vmovq	<rip>, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	vzeroupper
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	jmp	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x200(%rax), %rdi
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vxorps	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	callq	<addr>
               	leaq	0xa0(%rsp), %rax
               	movups	%xmm0, 0xa0(%rsp)
               	jmp	<addr>

<check_masked_moves>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x158, %rsp            # imm = 0x158
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x260, %rsp            # imm = 0x260
               	andq	$-0x20, %rsp
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0xa0(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x9f(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x9e(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x9d(%rbp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x80(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x7f(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x7e(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x7d(%rbp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x60(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x5f(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x5e(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x5d(%rbp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	xorl	%r12d, %r12d
               	movl	$0x4, %ebx
               	movl	$0x10, %r13d
               	xorl	%r15d, %r15d
               	movl	%r13d, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r15d
               	jge	<addr>
               	movl	%ebx, %ecx
               	imull	%r15d, %ecx
               	leal	(%rcx,%rbx), %edx
               	decl	%edx
               	movslq	%edx, %rdx
               	testb	$-0x80, -0x60(%rbp,%rdx)
               	je	<addr>
               	leaq	-0xa0(%rbp), %rax
               	movq	$0x0, -0xa8(%rbp)
               	movslq	%ecx, %rcx
               	leaq	(%rax,%rcx), %rsi
               	movq	%rbx, %rdx
               	leaq	-0xa8(%rbp), %rdi
               	callq	<addr>
               	movq	-0xa8(%rbp), %rdx
               	movl	%ebx, %esi
               	imull	%r15d, %esi
               	xorl	%ecx, %ecx
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	leal	(%rsi,%rcx), %edi
               	movslq	%edi, %rdi
               	movl	%ecx, %r8d
               	shll	$0x3, %r8d
               	movslq	%r8d, %r8
               	shrxq	%r8, %rdx, %r8
               	movb	%r8b, -0x40(%rbp,%rdi)
               	incl	%ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	jmp	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	incl	%r15d
               	movl	%r13d, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r15d
               	jl	<addr>
               	movups	-0x60(%rbp), %xmm14
               	movups	%xmm14, -0x100(%rbp)
               	vmovups	-0x60(%rbp), %ymm14
               	vmovups	%ymm14, -0x120(%rbp)
               	movups	-0x80(%rbp), %xmm14
               	movups	%xmm14, -0x130(%rbp)
               	vmovups	-0x80(%rbp), %ymm14
               	vmovups	%ymm14, -0x150(%rbp)
               	cmpl	$0x4, %ebx
               	jne	<addr>
               	cmpl	$0x10, %r13d
               	jne	<addr>
               	leaq	-0xa0(%rbp), %r8
               	movups	-0x100(%rbp), %xmm14
               	movups	%xmm14, 0x1d0(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	-0xe8(%rbp), %edi
               	movl	%edi, 0x1e0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	%ecx, -0xe8(%rbp)
               	cmpl	$0x0, 0x1d0(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0xe8(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x2, %rdi
               	addq	%r8, %rdi
               	movl	(%rdi), %r10d
               	movl	%r10d, (%rsi)
               	jmp	<addr>
               	movups	0x1e0(%rsp), %xmm0
               	movups	%xmm0, 0x1c0(%rsp)
               	leaq	-0xa0(%rbp), %r8
               	movups	-0x100(%rbp), %xmm14
               	movups	%xmm14, 0x1f0(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	-0xe0(%rbp), %edi
               	movl	%edi, 0x200(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	%ecx, %cs:-0xe0(%rbp)
               	cmpl	$0x0, 0x1f0(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0xe0(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x2, %rdi
               	addq	%r8, %rdi
               	movl	(%rdi), %r10d
               	movl	%r10d, (%rsi)
               	jmp	<addr>
               	movups	0x200(%rsp), %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x1c0(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %r12
               	xorl	%r15d, %r15d
               	movl	%r13d, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r15d
               	jge	<addr>
               	movl	%ebx, %ecx
               	imull	%r15d, %ecx
               	leal	(%rcx,%rbx), %edx
               	decl	%edx
               	movslq	%edx, %rdx
               	testb	$-0x80, -0x60(%rbp,%rdx)
               	je	<addr>
               	leaq	-0x80(%rbp), %rax
               	movq	$0x0, -0xa8(%rbp)
               	movslq	%ecx, %rcx
               	leaq	(%rax,%rcx), %rsi
               	movq	%rbx, %rdx
               	leaq	-0xa8(%rbp), %rdi
               	vzeroupper
               	callq	<addr>
               	movq	%cs:-0xa8(%rbp), %rdx
               	movl	%ebx, %esi
               	imull	%r15d, %esi
               	xorl	%ecx, %ecx
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	leal	(%rsi,%rcx), %edi
               	movslq	%edi, %rdi
               	movl	%ecx, %r8d
               	shll	$0x3, %r8d
               	movslq	%r8d, %r8
               	shrxq	%r8, %rdx, %r8
               	movb	%r8b, -0x40(%rbp,%rdi)
               	incl	%ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	jmp	<addr>
               	leaq	-0xa0(%rbp), %rax
               	jmp	<addr>
               	incl	%r15d
               	movl	%r13d, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r15d
               	jl	<addr>
               	xorl	%r14d, %r14d
               	leaq	-0x20(%rbp), %rax
               	leaq	(%rax,%r13), %r15
               	jmp	<addr>
               	orq	%rcx, %r12
               	incq	%r14
               	cmpl	$0x2, %r14d
               	jge	<addr>
               	leaq	%cs:-0x20(%rbp), %rax
               	leaq	-0xa0(%rbp), %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	cmpl	$0x4, %ebx
               	jne	<addr>
               	cmpl	$0x10, %r13d
               	jne	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	movups	-0x100(%rbp), %xmm14
               	vmovd	%xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vmovd	%xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x20(%rbp)
               	movups	-0x100(%rbp), %xmm14
               	vpextrd	$0x1, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vpextrd	$0x1, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x1c(%rbp)
               	movups	-0x100(%rbp), %xmm14
               	vpextrd	$0x2, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vpextrd	$0x2, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x18(%rbp)
               	movups	-0x100(%rbp), %xmm14
               	vpextrd	$0x3, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vpextrd	$0x3, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x14(%rbp)
               	movq	%r13, %rdx
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	-0xa0(%rbp), %rax
               	leaq	(%rax,%r13), %rsi
               	movl	$0x20, %edx
               	subq	%r13, %rdx
               	movq	%r15, %rdi
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	jmp	<addr>
               	movups	-0x100(%rbp), %xmm14
               	vmovd	%xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vmovd	%xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x20(%rbp)
               	movups	-0x100(%rbp), %xmm14
               	vpextrd	$0x1, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vpextrd	$0x1, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x1c(%rbp)
               	movups	-0x100(%rbp), %xmm14
               	vpextrd	$0x2, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vpextrd	$0x2, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x18(%rbp)
               	movups	-0x100(%rbp), %xmm14
               	vpextrd	$0x3, %xmm14, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vpextrd	$0x3, %xmm14, %eax
               	movslq	%eax, %rax
               	movl	%eax, -0x14(%rbp)
               	jmp	<addr>
               	cmpl	$0x4, %ebx
               	jne	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0x140(%rsp)
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	%ymm14, 0x160(%rsp)
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	cmpl	$0x0, 0x140(%rsp,%rcx,4)
               	jge	<addr>
               	movl	%cs:0x160(%rsp,%rcx,4), %edx
               	movl	%edx, -0x20(%rbp,%rcx,4)
               	jmp	<addr>
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0x180(%rsp)
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	%ymm14, 0x1a0(%rsp)
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	cmpl	$0x0, 0x180(%rsp,%rcx,4)
               	jge	<addr>
               	movl	0x1a0(%rsp,%rcx,4), %edx
               	movl	%edx, -0x20(%rbp,%rcx,4)
               	jmp	<addr>
               	cmpl	$0x10, %r13d
               	jne	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	movups	-0x100(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, -0x20(%rbp)
               	movups	-0x100(%rbp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, -0x18(%rbp)
               	jmp	<addr>
               	movups	-0x100(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	movq	%rax, %cs:-0x20(%rbp)
               	movups	-0x100(%rbp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movups	-0x130(%rbp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, -0x18(%rbp)
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	vmovups	-0x120(%rbp), %ymm14
               	vmovq	%xmm14, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovq	%xmm14, %rax
               	movq	%rax, -0x20(%rbp)
               	vmovups	-0x120(%rbp), %ymm14
               	vpextrq	$0x1, %xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, -0x18(%rbp)
               	vmovdqu	-0x110(%rbp), %xmm0
               	vmovq	%xmm0, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovdqu	-0x140(%rbp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, -0x10(%rbp)
               	vmovdqu	-0x110(%rbp), %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovdqu	-0x140(%rbp), %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, -0x8(%rbp)
               	jmp	<addr>
               	vmovups	-0x120(%rbp), %ymm14
               	vmovq	%xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovq	%xmm14, %rax
               	movq	%rax, %cs:-0x20(%rbp)
               	vmovups	-0x120(%rbp), %ymm14
               	vpextrq	$0x1, %xmm14, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vpextrq	$0x1, %xmm14, %rax
               	movq	%rax, -0x18(%rbp)
               	vmovdqu	-0x110(%rbp), %xmm0
               	vmovq	%xmm0, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovdqu	-0x140(%rbp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, -0x10(%rbp)
               	vmovdqu	-0x110(%rbp), %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	vmovdqu	-0x140(%rbp), %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, -0x8(%rbp)
               	jmp	<addr>
               	cmpl	$0x4, %ebx
               	jne	<addr>
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0x40(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	-0xd8(%rbp), %edi
               	movl	%edi, 0x60(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	%ecx, -0xd8(%rbp)
               	cmpl	$0x0, 0x40(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0xd8(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x2, %rdi
               	addq	%r8, %rdi
               	movl	(%rdi), %r10d
               	movl	%r10d, (%rsi)
               	jmp	<addr>
               	vmovups	0x60(%rsp), %ymm0
               	vmovups	%ymm0, (%rsp)
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0x80(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	%cs:-0xd0(%rbp), %edi
               	movl	%edi, 0xa0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	%ecx, -0xd0(%rbp)
               	cmpl	$0x0, 0x80(%rsp,%rax,4)
               	jge	<addr>
               	leaq	-0xd0(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x2, %rdi
               	addq	%r8, %rdi
               	movl	(%rdi), %r10d
               	movl	%r10d, (%rsi)
               	jmp	<addr>
               	vmovups	0xa0(%rsp), %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	leaq	(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %r12
               	jmp	<addr>
               	cmpl	$0x10, %r13d
               	jne	<addr>
               	leaq	-0xa0(%rbp), %r8
               	movups	-0x100(%rbp), %xmm14
               	movups	%xmm14, 0x210(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	-0xc8(%rbp), %rdi
               	movq	%rdi, 0x220(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	%rcx, -0xc8(%rbp)
               	cmpq	$0x0, 0x210(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0xc8(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	addq	%r8, %rdi
               	movq	(%rdi), %r10
               	movq	%r10, (%rsi)
               	jmp	<addr>
               	movups	0x220(%rsp), %xmm0
               	movups	%xmm0, 0x1c0(%rsp)
               	leaq	-0xa0(%rbp), %r8
               	movups	-0x100(%rbp), %xmm14
               	movups	%xmm14, 0x230(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	-0xc0(%rbp), %rdi
               	movq	%rdi, 0x240(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movq	%rcx, -0xc0(%rbp)
               	cmpq	$0x0, 0x230(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0xc0(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	addq	%r8, %rdi
               	movq	(%rdi), %r10
               	movq	%r10, (%rsi)
               	jmp	<addr>
               	movups	0x240(%rsp), %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x1c0(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %r12
               	jmp	<addr>
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0xc0(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	-0xb8(%rbp), %rdi
               	movq	%rdi, 0xe0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%rcx, -0xb8(%rbp)
               	cmpq	$0x0, 0xc0(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0xb8(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	addq	%r8, %rdi
               	movq	(%rdi), %r10
               	movq	%r10, (%rsi)
               	jmp	<addr>
               	vmovups	0xe0(%rsp), %ymm0
               	vmovups	%ymm0, (%rsp)
               	leaq	-0xa0(%rbp), %r8
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, 0x100(%rsp)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	-0xb0(%rbp), %rdi
               	movq	%rdi, 0x120(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%rcx, -0xb0(%rbp)
               	cmpq	$0x0, 0x100(%rsp,%rax,8)
               	jge	<addr>
               	leaq	-0xb0(%rbp), %rsi
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	addq	%r8, %rdi
               	movq	(%rdi), %r10
               	movq	%r10, (%rsi)
               	jmp	<addr>
               	vmovups	0x120(%rsp), %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	leaq	(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %r12
               	jmp	<addr>
               	vzeroupper
               	addq	$0x10, %r13
               	nopl	(%rax,%rax)
               	cmpl	$0x20, %r13d
               	jle	<addr>
               	addq	$0x4, %rbx
               	cmpl	$0x8, %ebx
               	jle	<addr>
               	movl	$0x8, %eax
               	xorl	%ecx, %ecx
               	testq	%r12, %r12
               	cmoveq	%rcx, %rax
               	leaq	-0x180(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<check_lane_access>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x78, %rsp
               	pushq	%rbx
               	subq	$0xa0, %rsp
               	andq	$-0x20, %rsp
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x60(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x5e(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x5c(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x5a(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x58(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x56(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x54(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x52(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x50(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x4e(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x4c(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x4a(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x48(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x46(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x44(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movw	%ax, -0x42(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, -0x40(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, -0x38(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, -0x30(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, -0x28(%rbp)
               	movswq	-0x60(%rbp), %rax
               	vpinsrw	$0x0, %eax, %xmm0, %xmm0
               	movswq	-0x5e(%rbp), %rcx
               	vpinsrw	$0x1, %ecx, %xmm0, %xmm0
               	movswq	-0x5c(%rbp), %rdx
               	vpinsrw	$0x2, %edx, %xmm0, %xmm0
               	movswq	-0x5a(%rbp), %rdi
               	vpinsrw	$0x3, %edi, %xmm0, %xmm0
               	movswq	-0x58(%rbp), %rdi
               	vpinsrw	$0x4, %edi, %xmm0, %xmm0
               	movswq	-0x56(%rbp), %rdi
               	vpinsrw	$0x5, %edi, %xmm0, %xmm0
               	movswq	-0x54(%rbp), %rdi
               	vpinsrw	$0x6, %edi, %xmm0, %xmm0
               	movswq	-0x52(%rbp), %rdi
               	vpinsrw	$0x7, %edi, %xmm0, %xmm0
               	movswq	-0x50(%rbp), %rsi
               	vpinsrw	$0x0, %esi, %xmm1, %xmm1
               	movswq	-0x4e(%rbp), %rsi
               	vpinsrw	$0x1, %esi, %xmm1, %xmm1
               	movswq	-0x4c(%rbp), %rsi
               	vpinsrw	$0x2, %esi, %xmm1, %xmm1
               	movswq	-0x4a(%rbp), %rsi
               	vpinsrw	$0x3, %esi, %xmm1, %xmm1
               	movswq	-0x48(%rbp), %rsi
               	vpinsrw	$0x4, %esi, %xmm1, %xmm1
               	movswq	-0x46(%rbp), %rsi
               	vpinsrw	$0x5, %esi, %xmm1, %xmm1
               	movswq	-0x44(%rbp), %rsi
               	vpinsrw	$0x6, %esi, %xmm1, %xmm1
               	movswq	-0x42(%rbp), %rsi
               	vpinsrw	$0x7, %esi, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vpinsrw	$0x0, %eax, %xmm0, %xmm0
               	vpinsrw	$0x1, %ecx, %xmm0, %xmm0
               	vpinsrw	$0x2, %edx, %xmm0, %xmm0
               	movswq	-0x5a(%rbp), %rax
               	vpinsrw	$0x3, %eax, %xmm0, %xmm0
               	movswq	-0x58(%rbp), %rax
               	vpinsrw	$0x4, %eax, %xmm0, %xmm0
               	movswq	-0x56(%rbp), %rax
               	vpinsrw	$0x5, %eax, %xmm0, %xmm0
               	movswq	-0x54(%rbp), %rax
               	vpinsrw	$0x6, %eax, %xmm0, %xmm0
               	movswq	-0x52(%rbp), %rax
               	vpinsrw	$0x7, %eax, %xmm0, %xmm0
               	movswq	-0x50(%rbp), %rax
               	vpinsrw	$0x0, %eax, %xmm1, %xmm1
               	movswq	-0x4e(%rbp), %rax
               	vpinsrw	$0x1, %eax, %xmm1, %xmm1
               	movswq	-0x4c(%rbp), %rax
               	vpinsrw	$0x2, %eax, %xmm1, %xmm1
               	movswq	-0x4a(%rbp), %rax
               	vpinsrw	$0x3, %eax, %xmm1, %xmm1
               	movswq	-0x48(%rbp), %rax
               	vpinsrw	$0x4, %eax, %xmm1, %xmm1
               	movswq	-0x46(%rbp), %rax
               	vpinsrw	$0x5, %eax, %xmm1, %xmm1
               	movswq	-0x44(%rbp), %rax
               	vpinsrw	$0x6, %eax, %xmm1, %xmm1
               	movswq	-0x42(%rbp), %rax
               	vpinsrw	$0x7, %eax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	(%rsp), %rdi
               	leaq	-0x60(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ebx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x60(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%bl
               	movzbq	%bl, %rbx
               	movsd	-0x40(%rbp), %xmm0
               	movsd	-0x38(%rbp), %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	movsd	-0x30(%rbp), %xmm1
               	movsd	-0x28(%rbp), %xmm2
               	vunpcklpd	%xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm2[0]
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movups	-0x40(%rbp), %xmm0
               	movups	-0x30(%rbp), %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vzeroupper
               	leaq	0x60(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movzwq	(%rsp), %rax
               	leaq	-0x60(%rbp), %rdx
               	movzwq	-0x60(%rbp), %rcx
               	cmpl	%ecx, %eax
               	movl	$0x1, %eax
               	jne	<addr>
               	movzwq	0x12(%rsp), %rcx
               	movzwq	-0x4e(%rbp), %rsi
               	cmpl	%esi, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movzwq	0x1e(%rsp), %rax
               	movzwq	-0x42(%rbp), %rcx
               	cmpl	%ecx, %eax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	-0x20(%rbp), %rsi
               	vmovups	(%rdx), %ymm14
               	vmovups	%ymm14, (%rsi)
               	movq	-0x40(%rbp), %rax
               	movw	%ax, -0x6(%rbp)
               	vmovups	(%rsp), %ymm0
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpinsrw	$0x5, %eax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rbx, %rax
               	leaq	-0x68(%rbp), %rcx
               	leaq	-0x40(%rbp), %rdx
               	movl	(%rdx), %r10d
               	movl	%r10d, (%rcx)
               	vzeroupper
               	movl	0x40(%rsp), %ecx
               	cmpl	-0x40(%rbp), %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	leaq	-0x80(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<check_transfers>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xa8, %rsp
               	pushq	%rbx
               	subq	$0xa0, %rsp
               	andq	$-0x20, %rsp
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0xa0(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x9f(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x9e(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x9d(%rbp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x20(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x1f(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x1e(%rbp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x1d(%rbp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	leaq	-0x80(%rbp), %rax
               	leaq	-0x20(%rbp), %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x10(%rax), %rdx
               	leaq	-0xa0(%rbp), %rax
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rdx)
               	movups	-0x1d(%rbp), %xmm0
               	movups	-0x9f(%rbp), %xmm1
               	vmovq	%xmm0, %rdx
               	vmovq	%rdx, %xmm2
               	vpextrq	$0x1, %xmm0, %rdx
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rdx, %xmm0, %xmm0
               	vmovq	%xmm1, %rdx
               	vmovq	%rdx, %xmm2
               	vpextrq	$0x1, %xmm1, %rdx
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rdx, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	leaq	-0x60(%rbp), %rsi
               	addq	$0x3, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rsi)
               	leaq	0x10(%rsi), %rcx
               	incq	%rax
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	leaq	(%rsp), %rdi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%bl
               	movzbq	%bl, %rbx
               	movups	-0x20(%rbp), %xmm0
               	movups	-0xa0(%rbp), %xmm1
               	vmovdqa	%xmm0, %xmm2
               	vinserti128	$0x1, %xmm1, %ymm2, %ymm2
               	vmovups	%ymm2, 0x20(%rsp)
               	vmovdqa	%xmm0, %xmm0
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rbx
               	leaq	-0x40(%rbp), %rax
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rax)
               	vmovups	%ymm14, 0x20(%rax)
               	vmovups	(%rsp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	movups	%xmm1, -0x3b(%rbp)
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	movups	%xmm0, -0x1f(%rbp)
               	leaq	0x5(%rax), %rdi
               	leaq	-0x60(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	-0x40(%rbp), %rax
               	leaq	0x21(%rax), %rdi
               	leaq	-0x60(%rbp), %rax
               	leaq	0x10(%rax), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rbx
               	leaq	-0x40(%rbp), %rdi
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rdi)
               	vmovups	%ymm14, 0x20(%rdi)
               	vmovups	0x20(%rsp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	movups	%xmm1, -0x40(%rbp)
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	movups	%xmm0, -0x20(%rbp)
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	-0x40(%rbp), %rax
               	leaq	0x20(%rax), %rdi
               	leaq	-0x80(%rbp), %rax
               	leaq	0x10(%rax), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rbx
               	leaq	-0x40(%rbp), %rdi
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rdi)
               	vmovups	%ymm14, 0x20(%rdi)
               	vmovups	0x40(%rsp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	movups	%xmm1, -0x40(%rbp)
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	movups	%xmm0, -0x20(%rbp)
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	-0x40(%rbp), %rax
               	leaq	0x20(%rax), %rdi
               	leaq	-0x80(%rbp), %rax
               	leaq	0x10(%rax), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rbx
               	leaq	<rip>, %rax # <addr>
               	vmovups	(%rsp), %ymm0
               	vmovups	%ymm0, 0x20(%rax)
               	leaq	0x20(%rax), %rdi
               	leaq	-0x60(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax # <addr>
               	vmovups	0x20(%rax), %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vmovups	-0x80(%rbp), %ymm0
               	vmovups	%ymm0, 0x80(%rsp)
               	vzeroupper
               	leaq	0x60(%rsp), %rdi
               	leaq	-0x60(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x80(%rsp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rbx
               	leaq	<rip>, %rdi # <addr>
               	vmovups	0x20(%rsp), %ymm0
               	vmovups	%ymm0, (%rdi)
               	leaq	<rip>, %rax # <addr>
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	%ymm0, (%rax)
               	vzeroupper
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rbx, %rcx
               	movl	$0x20, %eax
               	xorl	%edx, %edx
               	testq	%rcx, %rcx
               	cmoveq	%rdx, %rax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq

<check_tests>:
               	subq	$0x60, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x40(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x41(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x42(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x43(%rsp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	movabsq	$0x2545f4914f6cdd1d, %rdi # imm = 0x2545F4914F6CDD1D
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x60(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x61(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x62(%rsp,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdi, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x63(%rsp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movabsq	$0x2545f4914f6cdd1d, %r8 # imm = 0x2545F4914F6CDD1D
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x20, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%r8, %rax
               	shrq	$0x3e, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	movzbq	0x60(%rsp,%rcx), %rdi
               	movzbq	0x40(%rsp,%rcx), %rax
               	notl	%eax
               	andl	$0xff, %eax
               	andl	%eax, %edi
               	movb	%dil, 0x60(%rsp,%rcx)
               	jmp	<addr>
               	xorl	%r13d, %r13d
               	leaq	0x40(%rsp), %rax
               	movq	%rax, 0x30(%rsp)
               	leaq	0x60(%rsp), %rax
               	movq	%rax, 0x38(%rsp)
               	vpcmpeqd	%ymm4, %ymm4, %ymm4
               	movq	%r13, %r14
               	movq	%r13, %rcx
               	andq	$0x1, %rcx
               	movq	0x30(%rsp,%rcx,8), %r11
               	movq	%r13, %rcx
               	sarq	%rcx
               	movq	0x30(%rsp,%rcx,8), %rbx
               	movl	$0x1, %ecx
               	xorl	%eax, %eax
               	movq	%rcx, %rdi
               	movzbq	(%r11,%rax), %rsi
               	movzbq	(%rbx,%rax), %r8
               	movl	%esi, %edx
               	andl	%r8d, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andl	%edi, %edx
               	andnl	%r8d, %esi, %esi
               	testl	%esi, %esi
               	sete	%sil
               	movzbq	%sil, %rsi
               	andl	%ecx, %esi
               	movzbq	0x1(%r11,%rax), %rcx
               	movzbq	0x1(%rbx,%rax), %rdi
               	movl	%ecx, %r8d
               	andl	%edi, %r8d
               	testl	%r8d, %r8d
               	sete	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edx
               	andnl	%edi, %ecx, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %esi
               	movzbq	0x2(%r11,%rax), %rcx
               	movzbq	0x2(%rbx,%rax), %rdi
               	movl	%ecx, %r8d
               	andl	%edi, %r8d
               	testl	%r8d, %r8d
               	sete	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edx
               	andnl	%edi, %ecx, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %esi
               	movzbq	0x3(%r11,%rax), %rcx
               	movzbq	0x3(%rbx,%rax), %r8
               	movl	%ecx, %edi
               	andl	%r8d, %edi
               	testl	%edi, %edi
               	sete	%dil
               	movzbq	%dil, %rdi
               	andl	%edx, %edi
               	andnl	%r8d, %ecx, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%esi, %ecx
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%r11), %ymm1
               	vmovups	(%rbx), %ymm2
               	vpand	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rdx
               	orq	%rdx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	%edi, %eax
               	movl	$0x1, %eax
               	jne	<addr>
               	vpxor	%ymm4, %ymm1, %ymm0
               	vpand	%ymm2, %ymm0, %ymm0
               	vmovq	%xmm0, %rdx
               	vpextrq	$0x1, %xmm0, %rsi
               	orq	%rsi, %rdx
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rsi
               	orq	%rsi, %rdx
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rsi
               	orq	%rsi, %rdx
               	testq	%rdx, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	cmpl	%ecx, %edx
               	setne	%dl
               	movzbq	%dl, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	vpand	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rdx
               	orq	%rdx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	je	<addr>
               	vpxor	%ymm4, %ymm1, %ymm0
               	vpand	%ymm2, %ymm0, %ymm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rsi
               	orq	%rsi, %rax
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rsi
               	orq	%rsi, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rsi
               	orq	%rsi, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%edi, %edi
               	cmovneq	%rdx, %rcx
               	cmpl	%ecx, %eax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	movl	$0x4, %r10d
               	movl	$0x10, %r9d
               	leaq	-0x1(%r10), %rbp
               	jmp	<addr>
               	orq	%rax, %r14
               	addl	$0x10, %r9d
               	cmpl	$0x20, %r9d
               	jg	<addr>
               	movl	$0x1, %edx
               	movq	%rbp, %rax
               	movq	%rdx, %rsi
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movzbq	(%r11,%rax), %rcx
               	movzbq	(%rbx,%rax), %rdi
               	movl	%ecx, %r8d
               	andl	%edi, %r8d
               	andl	$0x80, %r8d
               	testl	%r8d, %r8d
               	sete	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %esi
               	andnl	%edi, %ecx, %ecx
               	andl	$0x80, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %edx
               	addq	%r10, %rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	cmpl	$0x4, %r10d
               	jne	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x10, %r9d
               	jne	<addr>
               	movups	(%r11), %xmm0
               	movups	(%rbx), %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%xmm1, %ecx
               	movslq	%ecx, %rcx
               	andq	%rcx, %rax
               	testq	%rax, %rax
               	setge	%cl
               	movzbq	%cl, %rcx
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x1, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x2, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x3, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%xmm1, %edi
               	movslq	%edi, %rdi
               	andnq	%rdi, %rax, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	vpextrd	$0x1, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x1, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vpextrd	$0x2, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x2, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vpextrd	$0x3, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x3, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vmovd	%xmm0, %edi
               	movslq	%edi, %rdi
               	vmovd	%xmm1, %r8d
               	movslq	%r8d, %r8
               	andq	%r8, %rdi
               	testq	%rdi, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	vpextrd	$0x1, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x1, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vpextrd	$0x2, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x2, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vpextrd	$0x3, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x3, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	xorl	%edi, %edi
               	testl	%r8d, %r8d
               	jne	<addr>
               	vmovd	%xmm0, %edi
               	movslq	%edi, %rdi
               	vmovd	%xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	vpextrd	$0x1, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x1, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vpextrd	$0x2, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x2, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vpextrd	$0x3, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x3, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	testl	%edi, %edi
               	sete	%dil
               	movzbq	%dil, %rdi
               	movl	$0x1, %r8d
               	cmpl	%edx, %eax
               	setne	%al
               	movzbq	%al, %rax
               	cmpl	%esi, %ecx
               	cmoveq	%rax, %r8
               	movl	$0x1, %eax
               	testq	%r8, %r8
               	jne	<addr>
               	xorl	%eax, %eax
               	testl	%edx, %edx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%esi, %esi
               	cmoveq	%rcx, %rax
               	cmpl	%eax, %edi
               	setne	%al
               	movzbq	%al, %rax
               	jmp	<addr>
               	cmpl	$0x4, %r10d
               	jne	<addr>
               	vmovups	(%r11), %ymm0
               	vmovups	(%rbx), %ymm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%xmm1, %ecx
               	movslq	%ecx, %rcx
               	andq	%rcx, %rax
               	testq	%rax, %rax
               	setge	%cl
               	movzbq	%cl, %rcx
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x1, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x2, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x3, %xmm1, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovd	%xmm2, %eax
               	movslq	%eax, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovd	%xmm2, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x1, %xmm2, %eax
               	movslq	%eax, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x1, %xmm2, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x2, %xmm2, %eax
               	movslq	%eax, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x2, %xmm2, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x3, %xmm2, %eax
               	movslq	%eax, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x3, %xmm2, %edi
               	movslq	%edi, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%xmm1, %edi
               	movslq	%edi, %rdi
               	andnq	%rdi, %rax, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	vpextrd	$0x1, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x1, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vpextrd	$0x2, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x2, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vpextrd	$0x3, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x3, %xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovd	%xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovd	%xmm2, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x1, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x1, %xmm2, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x2, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x2, %xmm2, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x3, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x3, %xmm2, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vmovd	%xmm0, %edi
               	movslq	%edi, %rdi
               	vmovd	%xmm1, %r8d
               	movslq	%r8d, %r8
               	andq	%r8, %rdi
               	testq	%rdi, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	vpextrd	$0x1, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x1, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vpextrd	$0x2, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x2, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vpextrd	$0x3, %xmm0, %edi
               	movslq	%edi, %rdi
               	vpextrd	$0x3, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovd	%xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovd	%xmm2, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x1, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x1, %xmm2, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x2, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x2, %xmm2, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x3, %xmm2, %edi
               	movslq	%edi, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x3, %xmm2, %r15d
               	movslq	%r15d, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	xorl	%edi, %edi
               	testl	%r8d, %r8d
               	jne	<addr>
               	vmovd	%xmm0, %edi
               	movslq	%edi, %rdi
               	vmovd	%xmm1, %r8d
               	movslq	%r8d, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	vpextrd	$0x1, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x1, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vpextrd	$0x2, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x2, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vpextrd	$0x3, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vpextrd	$0x3, %xmm1, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovd	%xmm2, %r8d
               	movslq	%r8d, %r8
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovd	%xmm2, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x1, %xmm2, %r8d
               	movslq	%r8d, %r8
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x1, %xmm2, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x2, %xmm2, %r8d
               	movslq	%r8d, %r8
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrd	$0x2, %xmm2, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrd	$0x3, %xmm0, %r8d
               	movslq	%r8d, %r8
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrd	$0x3, %xmm0, %r15d
               	movslq	%r15d, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	testl	%edi, %edi
               	sete	%dil
               	movzbq	%dil, %rdi
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %r9d
               	jne	<addr>
               	movups	(%r11), %xmm0
               	movups	(%rbx), %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%xmm1, %rcx
               	andq	%rcx, %rax
               	testq	%rax, %rax
               	setge	%cl
               	movzbq	%cl, %rcx
               	vpextrq	$0x1, %xmm0, %rax
               	vpextrq	$0x1, %xmm1, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vmovq	%xmm0, %rax
               	vmovq	%xmm1, %rdi
               	andnq	%rdi, %rax, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	vpextrq	$0x1, %xmm0, %rdi
               	vpextrq	$0x1, %xmm1, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vmovq	%xmm0, %rdi
               	vmovq	%xmm1, %r8
               	andq	%r8, %rdi
               	testq	%rdi, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	vpextrq	$0x1, %xmm0, %rdi
               	vpextrq	$0x1, %xmm1, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	xorl	%edi, %edi
               	testl	%r8d, %r8d
               	jne	<addr>
               	vmovq	%xmm0, %rdi
               	vmovq	%xmm1, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	vpextrq	$0x1, %xmm0, %rdi
               	vpextrq	$0x1, %xmm1, %r15
               	andnq	%r15, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	testl	%r8d, %r8d
               	sete	%dil
               	movzbq	%dil, %rdi
               	jmp	<addr>
               	vmovups	(%r11), %ymm0
               	vmovups	(%rbx), %ymm1
               	vmovq	%xmm0, %rax
               	vmovq	%xmm1, %rcx
               	andq	%rcx, %rax
               	testq	%rax, %rax
               	setge	%cl
               	movzbq	%cl, %rcx
               	vpextrq	$0x1, %xmm0, %rax
               	vpextrq	$0x1, %xmm1, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrq	$0x1, %xmm2, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrq	$0x1, %xmm2, %rdi
               	andq	%rdi, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	andl	%eax, %ecx
               	vmovq	%xmm0, %rax
               	vmovq	%xmm1, %rdi
               	andnq	%rdi, %rax, %rax
               	testq	%rax, %rax
               	setge	%al
               	movzbq	%al, %rax
               	vpextrq	$0x1, %xmm0, %rdi
               	vpextrq	$0x1, %xmm1, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrq	$0x1, %xmm2, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrq	$0x1, %xmm2, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %eax
               	vmovq	%xmm0, %rdi
               	vmovq	%xmm1, %r8
               	andq	%r8, %rdi
               	testq	%rdi, %rdi
               	setge	%r8b
               	movzbq	%r8b, %r8
               	vpextrq	$0x1, %xmm0, %rdi
               	vpextrq	$0x1, %xmm1, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrq	$0x1, %xmm2, %rdi
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpextrq	$0x1, %xmm2, %r15
               	andq	%r15, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	andl	%edi, %r8d
               	xorl	%edi, %edi
               	testl	%r8d, %r8d
               	jne	<addr>
               	vmovq	%xmm0, %rdi
               	vmovq	%xmm1, %r8
               	andnq	%r8, %rdi, %rdi
               	testq	%rdi, %rdi
               	setge	%dil
               	movzbq	%dil, %rdi
               	vpextrq	$0x1, %xmm0, %r8
               	vpextrq	$0x1, %xmm1, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %r8
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %r8
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %r15
               	andnq	%r15, %r8, %r8
               	testq	%r8, %r8
               	setge	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edi
               	testl	%edi, %edi
               	sete	%dil
               	movzbq	%dil, %rdi
               	jmp	<addr>
               	addq	$0x4, %r10
               	cmpl	$0x8, %r10d
               	jle	<addr>
               	jmp	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	incq	%r13
               	cmpl	$0x4, %r13d
               	jl	<addr>
               	vzeroupper
               	movl	$0x40, %eax
               	xorl	%ecx, %ecx
               	testq	%r14, %r14
               	cmoveq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x60, %rsp
               	retq

<check_permutes_and_halves>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x258, %rsp            # imm = 0x258
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x140, %rsp            # imm = 0x140
               	andq	$-0x20, %rsp
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, -0x68(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	imull	$0x4f6cdd1d, %eax, %r14d # imm = 0x4F6CDD1D
               	vmovd	%r14d, %xmm0
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, -0x64(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	imull	$0x4f6cdd1d, %eax, %r15d # imm = 0x4F6CDD1D
               	vpinsrd	$0x1, %r15d, %xmm0, %xmm0
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, -0x60(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	imull	$0x4f6cdd1d, %eax, %r13d # imm = 0x4F6CDD1D
               	movapd	%xmm0, %xmm1
               	vpinsrd	$0x2, %r13d, %xmm1, %xmm1
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, -0x5c(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	imull	$0x4f6cdd1d, %eax, %r12d # imm = 0x4F6CDD1D
               	vpinsrd	$0x3, %r12d, %xmm1, %xmm1
               	vmovdqa	%xmm1, %xmm4
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, -0x58(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	imull	$0x4f6cdd1d, %eax, %ecx # imm = 0x4F6CDD1D
               	vmovd	%ecx, %xmm2
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, -0x54(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdx
               	shrq	$0xc, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shlq	$0x19, %rdx
               	xorq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1b, %rdx
               	xorq	%rdx, %rax
               	imull	$0x4f6cdd1d, %eax, %edx # imm = 0x4F6CDD1D
               	vpinsrd	$0x1, %edx, %xmm2, %xmm2
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, -0x50(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	imull	$0x4f6cdd1d, %eax, %esi # imm = 0x4F6CDD1D
               	movapd	%xmm2, %xmm3
               	vpinsrd	$0x2, %esi, %xmm3, %xmm3
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	movl	%eax, -0x4c(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imull	$0x4f6cdd1d, %eax, %eax # imm = 0x4F6CDD1D
               	vpinsrd	$0x3, %eax, %xmm3, %xmm3
               	vinserti128	$0x1, %xmm3, %ymm4, %ymm4
               	vmovups	-0x68(%rbp), %ymm5
               	movq	%r14, %r8
               	andq	$0x3, %r8
               	movl	-0x68(%rbp,%r8,4), %edi
               	movl	%edi, -0x188(%rbp)
               	movq	%r15, %r8
               	andq	$0x3, %r8
               	movl	-0x68(%rbp,%r8,4), %edi
               	movl	%edi, -0x184(%rbp)
               	movq	%r13, %r8
               	andq	$0x3, %r8
               	movl	-0x68(%rbp,%r8,4), %edi
               	movl	%edi, -0x180(%rbp)
               	movq	%r12, %r8
               	andq	$0x3, %r8
               	movl	-0x68(%rbp,%r8,4), %edi
               	movl	%edi, -0x17c(%rbp)
               	movq	%rcx, %rdi
               	andq	$0x3, %rdi
               	orq	$0x4, %rdi
               	movl	-0x68(%rbp,%rdi,4), %edi
               	movl	%edi, -0x178(%rbp)
               	movq	%rdx, %rdi
               	andq	$0x3, %rdi
               	orq	$0x4, %rdi
               	movl	-0x68(%rbp,%rdi,4), %edi
               	movl	%edi, -0x174(%rbp)
               	movq	%rsi, %rdi
               	andq	$0x3, %rdi
               	orq	$0x4, %rdi
               	movl	-0x68(%rbp,%rdi,4), %edi
               	movl	%edi, -0x170(%rbp)
               	movq	%rax, %rdi
               	andq	$0x3, %rdi
               	orq	$0x4, %rdi
               	movl	-0x68(%rbp,%rdi,4), %edi
               	movl	%edi, -0x16c(%rbp)
               	vpermilps	%ymm4, %ymm5, %ymm6
               	vmovups	%ymm6, (%rsp)
               	leaq	-0x168(%rbp), %rdi
               	vmovups	%ymm6, (%rdi)
               	movups	%xmm0, -0x1e0(%rbp)
               	movups	%xmm1, -0x1f0(%rbp)
               	movq	%rcx, -0x1f8(%rbp)
               	movq	%rdx, -0x200(%rbp)
               	movups	%xmm2, -0x210(%rbp)
               	movq	%rsi, -0x218(%rbp)
               	movq	%rax, -0x220(%rbp)
               	movups	%xmm3, -0x230(%rbp)
               	vmovaps	%ymm4, %ymm14
               	vmovups	%ymm14, -0x1d0(%rbp)
               	vmovaps	%ymm5, %ymm14
               	vmovups	%ymm14, -0x1b0(%rbp)
               	leaq	-0x168(%rbp), %rdi
               	leaq	-0x188(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%bl
               	movzbq	%bl, %rbx
               	vmovdqu	-0x1b0(%rbp), %xmm0
               	vmovdqu	-0x1d0(%rbp), %xmm1
               	vpermilps	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x120(%rsp)
               	leaq	0x120(%rsp), %rdi
               	leaq	-0x188(%rbp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	-0x48(%rbp), %rax
               	leaq	-0x68(%rbp), %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	movq	-0x68(%rbp), %r10
               	movq	%r10, -0x238(%rbp)
               	movq	-0x60(%rbp), %r10
               	movq	%r10, -0x240(%rbp)
               	movq	-0x58(%rbp), %r10
               	movq	%r10, -0x248(%rbp)
               	movq	-0x50(%rbp), %r10
               	movq	%r10, -0x250(%rbp)
               	movups	-0x1e0(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	shrq	%rax
               	andq	$0x1, %rax
               	movq	-0x48(%rbp,%rax,8), %rax
               	movq	%rax, -0x148(%rbp)
               	movups	-0x1f0(%rbp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	shrq	%rax
               	andq	$0x1, %rax
               	movq	-0x48(%rbp,%rax,8), %rax
               	movq	%rax, -0x140(%rbp)
               	movups	-0x210(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	shrq	%rax
               	andq	$0x1, %rax
               	orq	$0x2, %rax
               	movq	-0x48(%rbp,%rax,8), %rax
               	movq	%rax, -0x138(%rbp)
               	movups	-0x230(%rbp), %xmm14
               	vpextrq	$0x1, %xmm14, %rax
               	shrq	%rax
               	andq	$0x1, %rax
               	orq	$0x2, %rax
               	movq	-0x48(%rbp,%rax,8), %rax
               	movq	%rax, -0x130(%rbp)
               	vmovups	-0x1b0(%rbp), %ymm14
               	vmovups	-0x1d0(%rbp), %ymm15
               	vpermilpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	leaq	-0x128(%rbp), %rax
               	vmovups	%ymm0, (%rax)
               	leaq	-0x128(%rbp), %rdi
               	leaq	-0x148(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	vmovdqu	-0x1b0(%rbp), %xmm0
               	vmovdqu	-0x1d0(%rbp), %xmm1
               	vpermilpd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x130(%rsp)
               	leaq	0x130(%rsp), %rdi
               	leaq	-0x148(%rbp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movq	-0x238(%rbp), %r10
               	movq	%r10, -0x148(%rbp)
               	movq	-0x250(%rbp), %r10
               	movq	%r10, -0x140(%rbp)
               	movq	-0x240(%rbp), %r10
               	movq	%r10, -0x138(%rbp)
               	movq	-0x248(%rbp), %r10
               	movq	%r10, -0x130(%rbp)
               	vmovups	-0x1b0(%rbp), %ymm14
               	vpermq	$0x9c, %ymm14, %ymm0    # ymm0 = ymm14[0,3,1,2]
               	vmovups	%ymm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x148(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	andq	$0x7, %r14
               	movl	-0x68(%rbp,%r14,4), %eax
               	movl	%eax, -0x188(%rbp)
               	andq	$0x7, %r15
               	movl	-0x68(%rbp,%r15,4), %eax
               	movl	%eax, -0x184(%rbp)
               	andq	$0x7, %r13
               	movl	-0x68(%rbp,%r13,4), %eax
               	movl	%eax, -0x180(%rbp)
               	andq	$0x7, %r12
               	movl	-0x68(%rbp,%r12,4), %ecx
               	movl	%ecx, -0x17c(%rbp)
               	movq	-0x1f8(%rbp), %rcx
               	andq	$0x7, %rcx
               	movl	-0x68(%rbp,%rcx,4), %ecx
               	movl	%ecx, -0x178(%rbp)
               	movq	-0x200(%rbp), %rcx
               	andq	$0x7, %rcx
               	movl	-0x68(%rbp,%rcx,4), %ecx
               	movl	%ecx, -0x174(%rbp)
               	movq	-0x218(%rbp), %rcx
               	andq	$0x7, %rcx
               	movl	-0x68(%rbp,%rcx,4), %ecx
               	movl	%ecx, -0x170(%rbp)
               	movq	-0x220(%rbp), %rcx
               	andq	$0x7, %rcx
               	movl	-0x68(%rbp,%rcx,4), %eax
               	movl	%eax, -0x16c(%rbp)
               	vmovups	-0x1b0(%rbp), %ymm14
               	vmovups	-0x1d0(%rbp), %ymm15
               	vpermd	%ymm14, %ymm15, %ymm0
               	vmovups	%ymm0, (%rsp)
               	leaq	(%rsp), %rdi
               	leaq	-0x188(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm0
               	leaq	-0x108(%rbp), %rsi
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rsi)
               	leaq	-0xe8(%rbp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0xc8(%rbp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	vroundps	$0x8, %ymm0, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vroundps	$0x1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	vroundps	$0x2, %ymm0, %ymm0
               	vmovups	%ymm0, 0x80(%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x60(%rsp), %rdi
               	leaq	-0xe8(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	movl	$0x1, %eax
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	0x80(%rsp), %rdi
               	leaq	-0xc8(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm0
               	leaq	-0xa8(%rbp), %rsi
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rsi)
               	leaq	-0x88(%rbp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	vroundpd	$0x3, %ymm0, %ymm1
               	vmovups	%ymm1, 0xa0(%rsp)
               	vroundpd	$0x2, %ymm0, %ymm1
               	vmovups	%ymm1, 0xc0(%rsp)
               	vroundpd	$0x1, %ymm0, %ymm0
               	vmovups	%ymm0, 0xe0(%rsp)
               	leaq	-0x68(%rbp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	vzeroupper
               	leaq	0xa0(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0xc0(%rsp), %rdi
               	leaq	-0x88(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	movl	$0x1, %eax
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	0xe0(%rsp), %rdi
               	leaq	-0x68(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm0
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm1
               	vdpps	$0xb5, %ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x100(%rsp)
               	leaq	-0x48(%rbp), %rsi
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rsi)
               	vzeroupper
               	leaq	0x100(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	orq	%rbx, %rax
               	movl	$0x80, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	leaq	-0x280(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ecx, %ecx
               	movabsq	$0x2545f4914f6cdd1d, %rdx # imm = 0x2545F4914F6CDD1D
               	leaq	<rip>, %rsi # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x20, %rax
               	movb	%al, (%rsi,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0x1(%rsi,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0x2(%rsi,%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rdx, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0x3(%rsi,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x400, %ecx            # imm = 0x400
               	jl	<addr>
               	xorl	%ebp, %ebp
               	movq	%rbp, %rbx
               	xorl	%edi, %edi
               	callq	<addr>
               	orl	%eax, %ebx
               	movl	$0x1, %edi
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	callq	<addr>
               	orl	%eax, %ebx
               	incl	%ebp
               	cmpl	$0xc8, %ebp
               	jl	<addr>
               	movq	%rbx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
